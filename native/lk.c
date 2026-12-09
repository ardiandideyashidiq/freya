// SPDX-License-Identifier: MIT
/*
 * MediaTek LK keeps panel init as arrays of
 *
 *	struct LCM_setting_table {
 *		u32 cmd;		0xfffc delay, 0xfffd end
 *		u8  count;		params, or ms for a delay
 *		u8  para_list[123];
 *	};
 *
 * 128 bytes each. Scanning a 2.4 MiB LK image for them on a 4 byte grid
 * is 600k candidate offsets, too many for a python loop.
 */
#include "freya.h"

#define LCM_ENTRY	128
#define LCM_PARAMS	(LCM_ENTRY - 5)
#define LCM_END		0xfffd

/* 1 if the entry at @p decodes, 2 for the end marker, 0 otherwise */
static int lcm_entry(const uint8_t *p)
{
	uint32_t cmd = (uint32_t)fr_le(p, 4);
	size_t i, used;

	if (cmd >= 0xfffa && cmd <= 0xfffe)
		used = 5;
	else if (cmd <= 0xff && p[4] <= LCM_PARAMS && (cmd || p[4]))
		used = 5 + p[4];
	else
		return 0;
	for (i = used; i < LCM_ENTRY; i++)
		if (p[i])
			return 0;
	return cmd == LCM_END ? 2 : 1;
}

/* (offset, entries) per LCM_setting_table run, returns the run count. */
EXPORT size_t fr_lcm_scan(const uint8_t *b, size_t n, size_t min_cmds,
			  uint64_t *out, size_t cap)
{
	size_t off = 0, found = 0;

	while (off + LCM_ENTRY <= n) {
		const uint8_t *p = b + off;
		size_t cnt = 0, real = 0, q = off;

		/* cheap reject: cmd bits 16..31 and the entry tail are zero */
		if (p[2] | p[3] | p[124] | p[125] | p[126] | p[127]) {
			off += 4;
			continue;
		}
		while (q + LCM_ENTRY <= n && lcm_entry(b + q) == 1) {
			real += fr_le(b + q, 4) <= 0xff;
			cnt++;
			q += LCM_ENTRY;
		}
		if (cnt < min_cmds || !real) {
			off += 4;
			continue;
		}
		if (found < cap) {
			out[2 * found] = off;
			out[2 * found + 1] = cnt;
		}
		found++;
		off = q;
	}
	return found;
}
