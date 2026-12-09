// SPDX-License-Identifier: MIT
/*
 * Repeating key XOR, the cheapest obfuscation vendor configs still use,
 * and a single byte key guess by printable ratio.
 */
#include "freya.h"

/* XOR @buf with a repeating @key, in place. */
EXPORT void fr_xor(uint8_t *buf, size_t n, const uint8_t *key, size_t klen)
{
	size_t i, j = 0;

	if (!klen)
		return;
	if (klen == 1) {
		for (i = 0; i < n; i++)
			buf[i] ^= key[0];
		return;
	}
	for (i = 0; i < n; i++) {
		buf[i] ^= key[j];
		if (++j == klen)
			j = 0;
	}
}

/* Single byte XOR key with the best printable ratio, ratio in @score. */
EXPORT int fr_xor1_guess(const uint8_t *buf, size_t n, double *score)
{
	size_t c[256] = { 0 };
	double best_r = -1.0;
	int k, b, best = 0;
	size_t i;

	if (!n) {
		*score = 0.0;
		return 0;
	}
	for (i = 0; i < n; i++)
		c[buf[i]]++;
	for (k = 0; k < 256; k++) {
		size_t pr = 0;
		double r;

		for (b = 0; b < 256; b++)
			if (c[b] && fr_isprint((uint8_t)(b ^ k)))
				pr += c[b];
		r = (double)pr / (double)n;
		if (r > best_r) {
			best_r = r;
			best = k;
		}
	}
	*score = best_r;
	return best;
}
