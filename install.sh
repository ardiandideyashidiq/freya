#!/usr/bin/env sh
set -eu

REPO="${FREYA_REPO:-ardiandideyashidiq/freya}"
INSTALL_DIR="${FREYA_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${FREYA_VERSION:-}"

need_cmd() {
    command -v "$1" >/dev/null 2>&1 || {
        echo "freya-install: missing required command: $1" >&2
        exit 1
    }
}

need_cmd curl
need_cmd tar

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
    Linux) ;;
    *)
        echo "freya-install: unsupported OS '$OS' (prebuilt binaries are Linux x86_64/aarch64 and Windows x86_64)" >&2
        exit 1
        ;;
esac

case "$ARCH" in
    x86_64 | amd64) TARGET="linux-x86_64" ;;
    aarch64 | arm64) TARGET="linux-aarch64" ;;
    *)
        echo "freya-install: unsupported architecture '$ARCH'" >&2
        exit 1
        ;;
esac

ARCHIVE="freya-${TARGET}.tar.gz"

if [ -n "$VERSION" ]; then
    BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
else
    if curl -fsSLI "https://github.com/${REPO}/releases/latest/download/${ARCHIVE}" >/dev/null 2>&1; then
        BASE_URL="https://github.com/${REPO}/releases/latest/download"
    else
        BASE_URL="https://github.com/${REPO}/releases/download/nightly"
    fi
fi

TMPDIR_PATH="$(mktemp -d)"
trap 'rm -rf "$TMPDIR_PATH"' EXIT

echo "Downloading ${ARCHIVE} from ${BASE_URL}..."
curl -fsSL "${BASE_URL}/${ARCHIVE}" -o "${TMPDIR_PATH}/${ARCHIVE}"

if curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "${TMPDIR_PATH}/SHA256SUMS.txt" 2>/dev/null; then
    EXPECTED="$(grep " ${ARCHIVE}\$" "${TMPDIR_PATH}/SHA256SUMS.txt" | awk '{print $1}' || true)"
    if [ -n "$EXPECTED" ]; then
        if command -v sha256sum >/dev/null 2>&1; then
            ACTUAL="$(sha256sum "${TMPDIR_PATH}/${ARCHIVE}" | awk '{print $1}')"
        elif command -v shasum >/dev/null 2>&1; then
            ACTUAL="$(shasum -a 256 "${TMPDIR_PATH}/${ARCHIVE}" | awk '{print $1}')"
        else
            ACTUAL=""
        fi
        if [ -n "$ACTUAL" ] && [ "$EXPECTED" != "$ACTUAL" ]; then
            echo "freya-install: checksum mismatch for ${ARCHIVE}" >&2
            exit 1
        fi
    fi
fi

mkdir -p "$INSTALL_DIR"
tar -C "$TMPDIR_PATH" -xzf "${TMPDIR_PATH}/${ARCHIVE}"
install -m 755 "${TMPDIR_PATH}/freya" "${INSTALL_DIR}/freya"
echo "Installed freya to ${INSTALL_DIR}/freya"

if [ "${FREYA_NO_SETUP:-0}" != "1" ]; then
    "${INSTALL_DIR}/freya" setup
fi

case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
        echo "Note: add ${INSTALL_DIR} to your PATH to run 'freya' directly."
        ;;
esac
