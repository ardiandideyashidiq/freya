// SPDX-License-Identifier: MIT
/*
 * Minimal ELF reader over a whole file in memory: little endian, ELF32
 * and ELF64. Enough for .modinfo of a vendor .ko and DT_NEEDED of a
 * vendor .so, without pulling a full ELF library through ctypes.
 */
#include "freya.h"

#define SHT_DYNAMIC	6
#define SHT_NOBITS	8
#define DT_NULL		0
#define DT_NEEDED	1

struct shdr {
	uint32_t name;
	uint32_t type;
	uint64_t off;
	uint64_t size;
	uint64_t link;
};

static int is64(const uint8_t *b)
{
	return b[4] == 2;
}

/* number of section headers, 0 if @b is not a little endian ELF */
static size_t elf_shnum(const uint8_t *b, size_t n)
{
	if (n < 0x40 || memcmp(b, "\x7f" "ELF", 4) || b[5] != 1)
		return 0;
	return (size_t)fr_le(b + (is64(b) ? 0x3c : 0x30), 2);
}

/* section header @i, -1 if it or the data it points at leaves the file */
static int elf_shdr(const uint8_t *b, size_t n, size_t i, struct shdr *s)
{
	int w = is64(b) ? 8 : 4;
	uint64_t shoff = fr_le(b + (is64(b) ? 0x28 : 0x20), w);
	uint64_t ent = fr_le(b + (is64(b) ? 0x3a : 0x2e), 2);
	const uint8_t *h;

	if (!ent || shoff > n || i >= (n - shoff) / ent)
		return -1;
	h = b + shoff + i * ent;
	if (h + (is64(b) ? 0x30 : 0x20) > b + n)
		return -1;
	s->name = (uint32_t)fr_le(h, 4);
	s->type = (uint32_t)fr_le(h + 4, 4);
	s->off = fr_le(h + (is64(b) ? 0x18 : 0x10), w);
	s->size = fr_le(h + (is64(b) ? 0x20 : 0x14), w);
	s->link = fr_le(h + (is64(b) ? 0x28 : 0x18), 4);
	if (s->type == SHT_NOBITS) {
		s->size = 0;		/* no bytes in the file to read */
		return 0;
	}
	return (s->off > n || s->size > n - s->off) ? -1 : 0;
}

/* File offset and size of section @name. 0 on success, -1 otherwise. */
EXPORT int fr_elf_section(const uint8_t *b, size_t n, const char *name,
			  uint64_t *off, uint64_t *size)
{
	size_t i, num = elf_shnum(b, n), len = strlen(name);
	struct shdr names, s;
	size_t shstrndx;

	if (!num)
		return -1;
	shstrndx = (size_t)fr_le(b + (is64(b) ? 0x3e : 0x32), 2);
	if (shstrndx >= num || elf_shdr(b, n, shstrndx, &names))
		return -1;
	for (i = 0; i < num; i++) {
		if (elf_shdr(b, n, i, &s) || s.name > names.size ||
		    len + 1 > names.size - s.name)
			continue;
		if (!memcmp(b + names.off + s.name, name, len + 1)) {
			*off = s.off;
			*size = s.size;
			return 0;
		}
	}
	return -1;
}

/* DT_NEEDED sonames, NUL separated. Bytes written, or FR_NOSPACE. */
EXPORT size_t fr_elf_needed(const uint8_t *b, size_t n, uint8_t *out, size_t cap)
{
	size_t i, num = elf_shnum(b, n), w = 0;
	int ent = num && is64(b) ? 16 : 8;
	struct shdr dyn, str;
	uint64_t p;

	for (i = 0; i < num; i++) {
		if (elf_shdr(b, n, i, &dyn) || dyn.type != SHT_DYNAMIC)
			continue;
		if (elf_shdr(b, n, (size_t)dyn.link, &str))
			return 0;
		for (p = dyn.off; p + ent <= dyn.off + dyn.size; p += ent) {
			uint64_t tag = fr_le(b + p, ent / 2);
			uint64_t val = fr_le(b + p + ent / 2, ent / 2);
			size_t l;

			if (tag == DT_NULL)
				break;
			if (tag != DT_NEEDED || val >= str.size)
				continue;
			l = strnlen((const char *)b + str.off + val, str.size - val);
			if (w + l + 1 > cap)
				return FR_NOSPACE;
			memcpy(out + w, b + str.off + val, l);
			out[w + l] = 0;
			w += l + 1;
		}
		break;
	}
	return w;
}
