use crate::error::{GdError, Result};

pub const KEY_XOR_MASK: u32 = 0x5555_5555;
const TABLE_MULTIPLIER: u32 = 39_916_801;

pub fn build_table(seed: u32) -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut k = seed;
    for entry in &mut table {
        k = k.rotate_right(1).wrapping_mul(TABLE_MULTIPLIER);
        *entry = k;
    }
    table
}

#[derive(Debug, Clone, Copy)]
pub struct BlockCursor {
    pub end: usize,
}

pub struct GdReader<'a> {
    data: &'a [u8],
    pos: usize,
    key: u32,
    table: [u32; 256],
}

impl<'a> GdReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            key: 0,
            table: [0u32; 256],
        }
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn read_raw_bytes(&mut self, len: usize) -> Result<&'a [u8]> {
        if self.pos + len > self.data.len() {
            return Err(GdError::UnexpectedEof {
                offset: self.pos,
                needed: len,
            });
        }
        let slice = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(slice)
    }

    fn update_key_bytes(&mut self, raw: &[u8]) {
        for &b in raw {
            self.key ^= self.table[b as usize];
        }
    }

    pub fn read_key(&mut self) -> Result<u32> {
        let raw = self.read_raw_bytes(4)?;
        let encoded = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
        let seed = encoded ^ KEY_XOR_MASK;
        self.key = seed;
        self.table = build_table(seed);
        Ok(seed)
    }

    pub fn read_u32(&mut self, update_key: bool) -> Result<u32> {
        let raw = self.read_raw_bytes(4)?;
        let bytes = [raw[0], raw[1], raw[2], raw[3]];
        let encoded = u32::from_le_bytes(bytes);
        let value = encoded ^ self.key;
        if update_key {
            self.update_key_bytes(&bytes);
        }
        Ok(value)
    }

    pub fn read_i32(&mut self, update_key: bool) -> Result<i32> {
        Ok(self.read_u32(update_key)? as i32)
    }

    pub fn read_f32(&mut self, update_key: bool) -> Result<f32> {
        Ok(f32::from_bits(self.read_u32(update_key)?))
    }

    pub fn read_u8(&mut self) -> Result<u8> {
        let raw = self.read_raw_bytes(1)?[0];
        let value = raw ^ (self.key as u8);
        self.key ^= self.table[raw as usize];
        Ok(value)
    }

    pub fn read_fixed_bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut out = [0u8; N];
        for slot in &mut out {
            *slot = self.read_u8()?;
        }
        Ok(out)
    }

    pub fn read_byte_vec(&mut self, len: usize) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            out.push(self.read_u8()?);
        }
        Ok(out)
    }

    pub fn read_string(&mut self) -> Result<String> {
        let offset = self.pos;
        let len = self.read_u32(true)? as usize;
        if len > self.remaining() {
            return Err(GdError::InvalidLength {
                offset,
                length: len as u32,
            });
        }
        let bytes = self.read_byte_vec(len)?;
        // Grim Dawn stores narrow strings as raw single-byte Latin-1 / Windows-1252.
        Ok(bytes.into_iter().map(char::from).collect())
    }

    pub fn read_wide_string(&mut self) -> Result<String> {
        let offset = self.pos;
        let char_len = self.read_u32(true)? as usize;
        let byte_len = char_len.checked_mul(2).ok_or(GdError::InvalidLength {
            offset,
            length: char_len as u32,
        })?;
        if byte_len > self.remaining() {
            return Err(GdError::InvalidLength {
                offset,
                length: char_len as u32,
            });
        }
        let mut units = Vec::with_capacity(char_len);
        for _ in 0..char_len {
            let lo = self.read_u8()?;
            let hi = self.read_u8()?;
            units.push(u16::from_le_bytes([lo, hi]));
        }
        String::from_utf16(&units).map_err(|_| GdError::InvalidUtf16(offset))
    }

    pub fn read_block_start(&mut self, expected_id: u32) -> Result<BlockCursor> {
        let actual_id = self.read_u32(true)?;
        if actual_id != expected_id {
            return Err(GdError::UnexpectedBlockId {
                expected: expected_id,
                actual: actual_id,
            });
        }
        let length = self.read_u32(false)? as usize;
        let end = self.pos + length;
        if end > self.data.len() {
            return Err(GdError::UnexpectedEof {
                offset: self.pos,
                needed: length,
            });
        }
        Ok(BlockCursor { end })
    }

    pub fn read_block_end(&mut self, block: BlockCursor) -> Result<()> {
        if self.pos != block.end {
            return Err(GdError::BlockBoundaryMismatch {
                expected: block.end,
                actual: self.pos,
            });
        }
        let terminator = self.read_u32(false)?;
        if terminator != 0 {
            return Err(GdError::InvalidBlockTerminator(terminator));
        }
        Ok(())
    }
}

pub struct BlockPatch {
    length_offset: usize,
    payload_start: usize,
    length_key: u32,
}

pub struct GdWriter {
    buf: Vec<u8>,
    key: u32,
    table: [u32; 256],
}

impl GdWriter {
    pub fn new(seed: u32) -> Self {
        let mut writer = Self {
            buf: Vec::new(),
            key: seed,
            table: build_table(seed),
        };
        let encoded_key = seed ^ KEY_XOR_MASK;
        writer.buf.extend_from_slice(&encoded_key.to_le_bytes());
        writer
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    fn update_key_bytes(&mut self, raw: &[u8]) {
        for &b in raw {
            self.key ^= self.table[b as usize];
        }
    }

    pub fn write_u32(&mut self, value: u32, update_key: bool) {
        let encoded = value ^ self.key;
        let bytes = encoded.to_le_bytes();
        self.buf.extend_from_slice(&bytes);
        if update_key {
            self.update_key_bytes(&bytes);
        }
    }

    pub fn write_i32(&mut self, value: i32, update_key: bool) {
        self.write_u32(value as u32, update_key);
    }

    pub fn write_f32(&mut self, value: f32, update_key: bool) {
        self.write_u32(value.to_bits(), update_key);
    }

    pub fn write_u8(&mut self, value: u8) {
        let encoded = value ^ (self.key as u8);
        self.buf.push(encoded);
        self.key ^= self.table[encoded as usize];
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u8(b);
        }
    }

    pub fn write_string(&mut self, value: &str) {
        let bytes: Vec<u8> = value.chars().map(|c| c as u8).collect();
        self.write_u32(bytes.len() as u32, true);
        self.write_bytes(&bytes);
    }

    pub fn write_wide_string(&mut self, value: &str) {
        let units: Vec<u16> = value.encode_utf16().collect();
        self.write_u32(units.len() as u32, true);
        for unit in units {
            let [lo, hi] = unit.to_le_bytes();
            self.write_u8(lo);
            self.write_u8(hi);
        }
    }

    pub fn write_block_start(&mut self, block_id: u32) -> BlockPatch {
        self.write_u32(block_id, true);
        let length_offset = self.buf.len();
        let length_key = self.key;
        // Block lengths never mutate key, so we can patch them once payload length is known.
        self.write_u32(0, false);
        let payload_start = self.buf.len();
        BlockPatch {
            length_offset,
            payload_start,
            length_key,
        }
    }

    pub fn write_block_end(&mut self, patch: BlockPatch) {
        let payload_len = (self.buf.len() - patch.payload_start) as u32;
        let encoded_len = (payload_len ^ patch.length_key).to_le_bytes();
        self.buf[patch.length_offset..patch.length_offset + 4].copy_from_slice(&encoded_len);
        self.write_u32(0, false);
    }
}
