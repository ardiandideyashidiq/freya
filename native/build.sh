#!/bin/sh
# Build the freya fast core. Output name is platform-specific so
# freya/native.py can find it without guessing.
set -e
cd "$(dirname "$0")"
case "$(uname -s)" in
  *NT*|*MINGW*|*MSYS*) OUT=fast.dll ;;
  Darwin)              OUT=libfast.dylib ;;
  *)                   OUT=libfast.so ;;
esac
CC="${CC:-gcc}"
"$CC" -O2 -Wall -Wextra -shared -fPIC -fvisibility=hidden -o "$OUT" *.c -lm
echo "built native/$OUT"
