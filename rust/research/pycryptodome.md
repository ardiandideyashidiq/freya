# Research: `pycryptodome` -> RustCrypto

## How `freya` uses `pycryptodome`
`freya/decrypt.py` is the only module importing `Crypto`:
1. `AES` (`from Crypto.Cipher import AES`) with modes:
   - `AES.MODE_CBC` (16-byte IV, followed by custom `_unpad` PKCS#7 check)
   - `AES.MODE_ECB` (followed by custom `_unpad` PKCS#7 check)
   - `AES.MODE_CTR` (`Counter.new(128, initial_value=int.from_bytes(iv, "big"))`)
   - `AES.MODE_CFB` (`AES.new(key, AES.MODE_CFB, iv).decrypt(data)`)
2. `ARC4` (`from Crypto.Cipher import ARC4`, `ARC4.new(key).decrypt(data)`).

Key sizes used/supported: AES-128 (16 bytes), AES-192 (24 bytes), AES-256 (32 bytes), and variable-length RC4 keys.

## Rust Crate Mapping (RustCrypto)
Pure-Rust crates from RustCrypto (all cross-compile cleanly to Linux `x86_64`, Linux `aarch64`, and Windows):
- **`aes`**: `Aes128`, `Aes192`, `Aes256`
- **`cbc`**: `cbc::Decryptor<Aes128 | Aes192 | Aes256>` (decrypt raw blocks without failing on bad padding, then run `freya`'s exact `_unpad` logic)
- **`ecb`**: `ecb::Decryptor<Aes128 | Aes192 | Aes256>`
- **`ctr`**: `ctr::Ctr128BE<Aes128 | Aes192 | Aes256>` (matches `Counter.new(128, initial_value=int.from_bytes(iv, "big"))`)
- **`cfb-mode`**: `cfb_mode::Decryptor<Aes128 | Aes192 | Aes256>`
- **`rc4`**: `rc4::Rc4<U1..U256>` (`Rc4::new_from_slice(key)`)

## Semantic Traps
- **Lenient PKCS#7 unpadding (`_unpad`)**: `freya/decrypt.py:_unpad` does *not* raise on invalid padding; if `1 <= n <= 16` and `data.endswith(bytes([n]) * n)`, it strips `n` bytes, otherwise it returns `data` as-is. Do **not** use RustCrypto's `decrypt_padded_vec_mut::<Pkcs7>` (which errors on invalid padding); instead decrypt unpadded blocks (`decrypt_blocks_mut` / `NoPadding` or block-by-block) and apply `_unpad` manually.
- **Unaligned input length**: `pycryptodome` raises `ValueError` for CBC/ECB if `len(data) % 16 != 0` (caught in `try_all` at `freya/decrypt.py:104`). Ensure the Rust port returns `Err` for non-multiple-of-16 lengths in CBC/ECB so `try_all` skips them identically.
- **CFB segment size**: `pycryptodome`'s `AES.new(key, AES.MODE_CFB, iv)` defaults to `segment_size=8` (CFB-8), whereas `cfb_mode::Decryptor` is full-block CFB-128 (`cfb8` crate is CFB-8)! Verify against `pycryptodome` with a recorded test case when porting `decrypt.py`, and use `cfb8` if CFB-8 is needed.
- **CTR counter width & endianness**: `Counter.new(128, initial_value=int.from_bytes(iv, "big"))` is a 128-bit big-endian counter (`Ctr128BE`), not `Ctr32BE`.

## Sources
- `freya/decrypt.py`
- RustCrypto docs: https://docs.rs/aes/latest/aes/, https://docs.rs/cbc/latest/cbc/, https://docs.rs/ecb/latest/ecb/, https://docs.rs/ctr/latest/ctr/, https://docs.rs/cfb-mode/latest/cfb_mode/, https://docs.rs/rc4/latest/rc4/
