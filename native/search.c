// SPDX-License-Identifier: MIT
/*
 * Substring search and ASCII string extraction over whole files.
 */
#include "freya.h"

/* Offset of @nd in @h, FR_NOSPACE if absent. */
EXPORT size_t fr_find(const uint8_t *h, size_t hn, const uint8_t *nd, size_t nn)
{
	const uint8_t *p = h, *end;

	if (!nn || nn > hn)
		return FR_NOSPACE;
	end = h + hn - nn + 1;
	while (p < end) {
		p = memchr(p, nd[0], (size_t)(end - p));
		if (!p)
			break;
		if (!memcmp(p, nd, nn))
			return (size_t)(p - h);
		p++;
	}
	return FR_NOSPACE;
}

/* (offset, length) of each 0x20..0x7e run >= @min_len, returns the run count. */
EXPORT size_t fr_strings(const uint8_t *b, size_t n, size_t min_len,
			 uint64_t *out, size_t cap)
{
	size_t i = 0, found = 0;

	while (i < n) {
		size_t start;

		while (i < n && (b[i] < 0x20 || b[i] > 0x7e))
			i++;
		start = i;
		while (i < n && b[i] >= 0x20 && b[i] <= 0x7e)
			i++;
		if (i - start < min_len || i == start)
			continue;
		if (found < cap) {
			out[2 * found] = start;
			out[2 * found + 1] = i - start;
		}
		found++;
	}
	return found;
}
