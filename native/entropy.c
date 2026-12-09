// SPDX-License-Identifier: MIT
/*
 * Byte statistics: entropy, histogram, printable ratio. These decide
 * whether a blob in a dump is ciphertext, compressed or plain.
 */
#include <math.h>

#include "freya.h"

/* Shannon entropy of @buf in bits per byte, 0..8. */
EXPORT double fr_entropy(const uint8_t *buf, size_t n)
{
	size_t c[256] = { 0 };
	double h = 0.0, inv;
	size_t i;

	if (!n)
		return 0.0;
	for (i = 0; i < n; i++)
		c[buf[i]]++;
	inv = 1.0 / (double)n;
	for (i = 0; i < 256; i++) {
		double p;

		if (!c[i])
			continue;
		p = (double)c[i] * inv;
		h -= p * log2(p);
	}
	return h;
}

/* 256 bin byte histogram of @buf into @out. */
EXPORT void fr_hist(const uint8_t *buf, size_t n, uint64_t *out)
{
	size_t i;

	memset(out, 0, 256 * sizeof(*out));
	for (i = 0; i < n; i++)
		out[buf[i]]++;
}

/* Number of printable ASCII bytes in @buf, tab/nl/cr included. */
EXPORT size_t fr_printable(const uint8_t *buf, size_t n)
{
	size_t i, p = 0;

	for (i = 0; i < n; i++)
		p += fr_isprint(buf[i]);
	return p;
}

/* Entropy of each @win sized window at @stride, returns the count. */
EXPORT size_t fr_entropy_windows(const uint8_t *buf, size_t n, size_t win,
				 size_t stride, double *out)
{
	size_t off, w = 0;

	if (!win || !stride || win > n)
		return 0;
	for (off = 0; off + win <= n; off += stride)
		out[w++] = fr_entropy(buf + off, win);
	return w;
}
