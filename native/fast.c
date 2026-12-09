/* SPDX-License-Identifier: MIT */
/* fast.c - entropy, xor, and search primitives, called via ctypes
 * from freya/native.py. build: native/build.sh */
#include <stddef.h>
#include <stdint.h>
#include <math.h>
#include <string.h>

#ifdef _WIN32
#define EXPORT __declspec(dllexport)
#else
#define EXPORT
#endif

/* shannon entropy in bits per byte, 0..8, over buf */
EXPORT double fr_entropy(const uint8_t *buf, size_t n) {
    if (n == 0) return 0.0;
    size_t c[256] = {0};
    for (size_t i = 0; i < n; i++) c[buf[i]]++;
    double h = 0.0, inv = 1.0 / (double)n;
    for (int i = 0; i < 256; i++) {
        if (!c[i]) continue;
        double p = (double)c[i] * inv;
        h -= p * log2(p);
    }
    return h;
}

/* fill a 256 long byte histogram */
EXPORT void fr_hist(const uint8_t *buf, size_t n, uint64_t *out) {
    memset(out, 0, 256 * sizeof(uint64_t));
    for (size_t i = 0; i < n; i++) out[buf[i]]++;
}

/* count printable ascii bytes, tab/nl/cr plus 0x20..0x7e */
EXPORT size_t fr_printable(const uint8_t *buf, size_t n) {
    size_t p = 0;
    for (size_t i = 0; i < n; i++) {
        uint8_t b = buf[i];
        if (b == 9 || b == 10 || b == 13 || (b >= 0x20 && b <= 0x7e)) p++;
    }
    return p;
}

/* xor buf by a repeating key, in place. fast path for keylen 1 */
EXPORT void fr_xor(uint8_t *buf, size_t n, const uint8_t *key, size_t klen) {
    if (klen == 0) return;
    if (klen == 1) {
        uint8_t k = key[0];
        for (size_t i = 0; i < n; i++) buf[i] ^= k;
        return;
    }
    size_t j = 0;
    for (size_t i = 0; i < n; i++) {
        buf[i] ^= key[j];
        if (++j == klen) j = 0;
    }
}

/* find needle in haystack, returns offset or (size_t)-1 */
EXPORT size_t fr_find(const uint8_t *h, size_t hn, const uint8_t *nd, size_t nn) {
    if (nn == 0 || nn > hn) return (size_t)-1;
    const uint8_t first = nd[0];
    size_t last = hn - nn;
    for (size_t i = 0; i <= last; i++) {
        if (h[i] != first) continue;
        if (memcmp(h + i, nd, nn) == 0) return i;
    }
    return (size_t)-1;
}

/* guess the single byte xor key that maximises printable ascii ratio
 * returns the best key byte, writes ratio 0..1 into *score */
EXPORT int fr_xor1_guess(const uint8_t *buf, size_t n, double *score) {
    if (n == 0) { *score = 0; return 0; }
    size_t c[256] = {0};
    for (size_t i = 0; i < n; i++) c[buf[i]]++;
    int best = 0; double bestr = -1;
    for (int k = 0; k < 256; k++) {
        size_t pr = 0;
        for (int b = 0; b < 256; b++) {
            if (!c[b]) continue;
            uint8_t x = (uint8_t)(b ^ k);
            if (x == 9 || x == 10 || x == 13 || (x >= 0x20 && x <= 0x7e)) pr += c[b];
        }
        double r = (double)pr / (double)n;
        if (r > bestr) { bestr = r; best = k; }
    }
    *score = bestr;
    return best;
}

/* sliding window entropy, one value per win-sized block at stride step,
 * written into out which the caller sized, returns window count */
EXPORT size_t fr_entropy_windows(const uint8_t *buf, size_t n,
                                 size_t win, size_t stride, double *out) {
    if (win == 0 || win > n) return 0;
    size_t w = 0;
    for (size_t off = 0; off + win <= n; off += stride) {
        out[w++] = fr_entropy(buf + off, win);
    }
    return w;
}
