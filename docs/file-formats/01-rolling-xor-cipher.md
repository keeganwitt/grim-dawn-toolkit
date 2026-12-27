# Grim Dawn Rolling XOR Stream Format (`.gdc`, `.gst`, `.gsh`)

Reference implementation: [`crates/gd-core/src/cipher.rs`](../../crates/gd-core/src/cipher.rs)

Grim Dawn save files (`player.gdc`) and shared transfer stash files (`transfer.gst`, `transfer.gsh`, `transfer.dst`, `transfer.dsh`) are **not** cryptographically encrypted. They use a deterministic, self-synchronizing rolling XOR obfuscation stream with little-endian primitives and length-framed blocks.

---

## 1. Key Header & Lookup Table

The first 4 bytes of every save or stash file are a little-endian `u32`:

```text
raw_key = read_u32_le(0..4)
seed    = raw_key ^ 0x5555_5555
```

A 256-entry `u32` lookup table is derived from `seed`:

```text
k = seed
for i in 0..256:
    k = rotr32(k, 1).wrapping_mul(39_916_801)
    table[i] = k
```

The running state `key` starts at `seed`.

### `seed = 0` (Un-obfuscated Mode)

If `raw_key == 0x5555_5555`, then `seed == 0`, every entry in `table` is `0`, and `key` remains `0` for the entire file. Grim Dawn natively reads files written with `seed = 0`. For round-trip fidelity, `gd-core` preserves the original file's `key_seed` when re-writing (`to_bytes()`), and also exposes `to_bytes_with_seed(seed)`.

---

## 2. Primitive Read/Write Rules

All multi-byte integers and IEEE-754 floats are **little-endian**.

| Primitive | Wire Size | Decoding | Key Update |
| --- | --- | --- | --- |
| `u8` | 1 byte | `val = raw ^ (key as u8)` | Always: `key ^= table[raw]` |
| `u32` / `i32` / `f32` (`update = true`) | 4 bytes | `val = raw_u32 ^ key` | For each ciphertext byte `b` in `raw[0..4]`: `key ^= table[b]` |
| `u32` (`update = false`) | 4 bytes | `val = raw_u32 ^ key` | **None** (`key` unchanged) |
| Fixed byte array (`[u8; N]`) | `N` bytes | `N` consecutive `read_u8()` calls | Updated per byte |
| Narrow string (`String`) | `4 + len` | `len = read_u32(true)`, then `len` `read_u8()` bytes (Latin-1 / Windows-1252) | Updated per byte |
| Wide string (`UTF-16LE`) | `4 + 2*len` | `char_len = read_u32(true)`, then `char_len` UTF-16LE code units read byte-by-byte via `read_u8()` | Updated per byte |

> **Critical invariant:** Key updates always use the **ciphertext (on-disk) bytes**, never the plaintext bytes. When writing, XOR plaintext with `key` to produce ciphertext bytes first, then fold those ciphertext bytes through `table`.

---

## 3. Block Framing

Most sections are wrapped in a framed block:

```text
block_id   : u32 (update_key = true)
block_len  : u32 (update_key = false)   // byte length of payload ONLY (excludes terminator)
payload    : [u8; block_len]
terminator : u32 (update_key = false)   // MUST decode to 0
```

Because `block_len` is read and written with `update_key = false`:
1. Writers can emit a placeholder `0 ^ key` for `block_len`, remember `(length_offset, payload_start, length_key)`, write the payload, and patch `length_offset` with `(payload_len ^ length_key)` without disturbing the stream key.
2. Readers verify that `cursor == payload_start + block_len` immediately before reading the `0` terminator (`GdError::BlockBoundaryMismatch`).
3. The trailing `0` terminator also uses `update_key = false`, so its on-disk value is `0 ^ current_key == current_key`.
