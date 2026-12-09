/* SPDX-License-Identifier: MIT */
/*
 * Shared bits of the freya native core. Every exported fr_*() takes a
 * byte buffer plus its length and never reads past it, the buffers come
 * straight out of untrusted firmware dumps.
 */
#ifndef FREYA_H
#define FREYA_H

#include <stddef.h>
#include <stdint.h>
#include <string.h>

#ifdef _WIN32
#define EXPORT __declspec(dllexport)
#else
#define EXPORT __attribute__((visibility("default")))
#endif

/* (size_t)-1, returned when a caller supplied buffer is too small */
#define FR_NOSPACE ((size_t)-1)

/* little endian load of @w bytes, w <= 8 */
static inline uint64_t fr_le(const uint8_t *p, int w)
{
	uint64_t v = 0;

	while (w--)
		v = (v << 8) | p[w];
	return v;
}

static inline int fr_isprint(uint8_t c)
{
	return c == 9 || c == 10 || c == 13 || (c >= 0x20 && c <= 0x7e);
}

#endif /* FREYA_H */
