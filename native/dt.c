// SPDX-License-Identifier: MIT
/*
 * Devicetree binding scan. A mainline checkout holds ~6500 binding
 * files, pulling the vendor,name tokens out of them is the hot loop of
 * `freya dts --linux`.
 */
#include "freya.h"

static int tok_head(uint8_t c)
{
	return (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9');
}

static int tok_vendor(uint8_t c)
{
	return tok_head(c) || c == '-';
}

static int tok_tail(uint8_t c)
{
	return tok_head(c) || c == '.' || c == '+' || c == '_' || c == '-';
}

/* vendor,name tokens NUL separated, bytes written or FR_NOSPACE. */
EXPORT size_t fr_compat_tokens(const uint8_t *b, size_t n, uint8_t *out, size_t cap)
{
	size_t i = 0, w = 0;

	while (i < n) {
		size_t j, k;

		if (!tok_head(b[i])) {
			i++;
			continue;
		}
		for (j = i + 1; j < n && tok_vendor(b[j]); j++)
			;
		if (j + 1 >= n || b[j] != ',' || !tok_head(b[j + 1])) {
			i = j;
			continue;
		}
		for (k = j + 2; k < n && tok_tail(b[k]); k++)
			;
		if (w + (k - i) + 1 > cap)
			return FR_NOSPACE;
		memcpy(out + w, b + i, k - i);
		w += k - i;
		out[w++] = 0;
		i = k;
	}
	return w;
}
