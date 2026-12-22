//! A small, bounds-checked FlatBuffers reader: tables, vectors and strings.

use crate::{Result, err};

pub fn u8_at(b: &[u8], at: usize) -> Result<u8> {
    b.get(at).copied().ok_or_else(|| err("read past the end"))
}

fn bytes<const N: usize>(b: &[u8], at: usize) -> Result<[u8; N]> {
    let end = at.checked_add(N).ok_or_else(|| err("offset overflow"))?;
    let slice = b.get(at..end).ok_or_else(|| err("read past the end"))?;
    Ok(slice.try_into().expect("slice has N bytes"))
}

pub fn u16_at(b: &[u8], at: usize) -> Result<u16> {
    bytes(b, at).map(u16::from_le_bytes)
}

pub fn u32_at(b: &[u8], at: usize) -> Result<u32> {
    bytes(b, at).map(u32::from_le_bytes)
}

pub fn f32_at(b: &[u8], at: usize) -> Result<f32> {
    bytes(b, at).map(f32::from_le_bytes)
}

/// Follows the relative offset stored at `at`.
fn follow(b: &[u8], at: usize) -> Result<usize> {
    Ok(at + u32_at(b, at)? as usize)
}

#[derive(Clone, Copy)]
pub struct Table<'a> {
    buf: &'a [u8],
    pos: usize,
    vtable: usize,
    vtable_len: usize,
}

/// A vector: where its first element is, and how many there are.
#[derive(Clone, Copy)]
pub struct Vector<'a> {
    pub buf: &'a [u8],
    pub start: usize,
    pub len: usize,
}

impl<'a> Table<'a> {
    pub fn root(buf: &'a [u8]) -> Result<Self> {
        Self::at(buf, follow(buf, 0)?)
    }

    fn at(buf: &'a [u8], pos: usize) -> Result<Self> {
        let back = u32_at(buf, pos)? as i32;
        let vtable =
            usize::try_from(pos as i64 - i64::from(back)).map_err(|_| err("bad vtable"))?;
        let vtable_len = u16_at(buf, vtable)? as usize;
        Ok(Self {
            buf,
            pos,
            vtable,
            vtable_len,
        })
    }

    /// Where field `i` is stored, or None when it has its default value.
    fn field(&self, i: usize) -> Result<Option<usize>> {
        let at = 4 + 2 * i;
        if at + 2 > self.vtable_len {
            return Ok(None);
        }
        let offset = u16_at(self.buf, self.vtable + at)? as usize;
        Ok((offset != 0).then_some(self.pos + offset))
    }

    pub fn has(&self, i: usize) -> Result<bool> {
        Ok(self.field(i)?.is_some())
    }

    pub fn u8(&self, i: usize) -> Result<u8> {
        self.field(i)?.map_or(Ok(0), |at| u8_at(self.buf, at))
    }

    pub fn u16(&self, i: usize) -> Result<u16> {
        self.field(i)?.map_or(Ok(0), |at| u16_at(self.buf, at))
    }

    pub fn u32(&self, i: usize) -> Result<u32> {
        self.field(i)?.map_or(Ok(0), |at| u32_at(self.buf, at))
    }

    pub fn bytes8(&self, i: usize) -> Result<[u8; 8]> {
        self.field(i)?.map_or(Ok([0; 8]), |at| bytes(self.buf, at))
    }

    pub fn table(&self, i: usize) -> Result<Option<Table<'a>>> {
        self.field(i)?
            .map(|at| Self::at(self.buf, follow(self.buf, at)?))
            .transpose()
    }

    /// Field `i` as a vector of `size` byte elements. A missing vector is empty.
    pub fn vector(&self, i: usize, size: usize) -> Result<Vector<'a>> {
        let Some(at) = self.field(i)? else {
            return Ok(Vector {
                buf: self.buf,
                start: 0,
                len: 0,
            });
        };
        Vector::at(self.buf, follow(self.buf, at)?, size)
    }

    pub fn tables(&self, i: usize) -> Result<Vec<Table<'a>>> {
        let v = self.vector(i, 4)?;
        (0..v.len)
            .map(|k| Self::at(v.buf, follow(v.buf, v.start + 4 * k)?))
            .collect()
    }

    pub fn string(&self, i: usize) -> Result<Option<String>> {
        let v = self.vector(i, 1)?;
        Ok((v.len > 0).then(|| v.text()))
    }

    pub fn strings(&self, i: usize) -> Result<Vec<String>> {
        let v = self.vector(i, 4)?;
        (0..v.len)
            .map(|k| Ok(Vector::at(v.buf, follow(v.buf, v.start + 4 * k)?, 1)?.text()))
            .collect()
    }
}

impl<'a> Vector<'a> {
    fn at(buf: &'a [u8], at: usize, size: usize) -> Result<Self> {
        let len = u32_at(buf, at)? as usize;
        let start = at + 4;
        if len
            .checked_mul(size)
            .and_then(|n| n.checked_add(start))
            .is_none_or(|end| end > buf.len())
        {
            return Err(err("vector past the end"));
        }
        Ok(Self { buf, start, len })
    }

    /// The bytes of a vector of bytes.
    pub fn bytes(&self) -> &'a [u8] {
        &self.buf[self.start..self.start + self.len]
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(self.bytes()).into_owned()
    }

    pub fn u16s(&self) -> Result<Vec<u16>> {
        (0..self.len)
            .map(|k| u16_at(self.buf, self.start + 2 * k))
            .collect()
    }

    pub fn u32s(&self) -> Result<Vec<u32>> {
        (0..self.len)
            .map(|k| u32_at(self.buf, self.start + 4 * k))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Root at 16. Its vtable at 4 has three fields: a u16, nothing, a string.
    const BUF: [u8; 34] = [
        16, 0, 0, 0, // root offset
        10, 0, 12, 0, 4, 0, 0, 0, 8, 0, 0, 0, // vtable, padding
        12, 0, 0, 0, 7, 1, 0, 0, 4, 0, 0, 0, // table
        2, 0, 0, 0, b'h', b'i', // string
    ];

    #[test]
    fn reads_fields_and_defaults() {
        let t = Table::root(&BUF).unwrap();
        assert_eq!(t.u16(0).unwrap(), 263);
        assert_eq!(t.u32(1).unwrap(), 0);
        assert_eq!(t.string(2).unwrap().as_deref(), Some("hi"));
        assert_eq!(t.u8(9).unwrap(), 0);
    }

    #[test]
    fn cut_off_data_is_an_error() {
        for n in 0..BUF.len() {
            let t = Table::root(&BUF[..n]);
            assert!(t.and_then(|t| t.string(2)).is_err(), "{n} bytes");
        }
    }
}
