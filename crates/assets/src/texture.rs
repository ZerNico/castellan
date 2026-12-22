//! Decodes `.sctx` textures: a FlatBuffers header, a table of mip levels,
//! then ASTC blocks or plain pixels, sometimes zstd compressed.

use crate::flat::{Table, u32_at};
use crate::{Result, err, unzstd};

pub struct Texture {
    pub width: usize,
    pub height: usize,
    /// RGBA with premultiplied alpha.
    pub pixels: Vec<[u8; 4]>,
}

/// Block size for the pixel format numbers of Apple's Metal, which the files
/// use. The sRGB versions (186 to 200) hold the same data as the plain ones (204 to 218).
fn astc_block(format: u32) -> Option<(usize, usize)> {
    let linear = if (186..=200).contains(&format) {
        format + 18
    } else {
        format
    };
    Some(match linear {
        204 => (4, 4),
        205 => (5, 4),
        206 => (5, 5),
        207 => (6, 5),
        208 => (6, 6),
        210 => (8, 5),
        211 => (8, 6),
        212 => (8, 8),
        213 => (10, 5),
        214 => (10, 6),
        215 => (10, 8),
        216 => (10, 10),
        217 => (12, 10),
        218 => (12, 12),
        _ => return None,
    })
}

const RGBA8: [u32; 2] = [70, 71];

pub fn decode(file: &[u8]) -> Result<Texture> {
    let header = u32_at(file, 0)? as usize;
    let t = Table::root(
        file.get(4..4 + header)
            .ok_or_else(|| err("texture header cut off"))?,
    )?;
    let (format, width, height) = (t.u32(1)?, t.u16(2)? as usize, t.u16(3)? as usize);
    if width == 0 || height == 0 {
        return Err(err("empty texture"));
    }
    let levels = u32_at(file, 4 + header)? as usize;
    let data = file
        .get(8 + header + levels..)
        .ok_or_else(|| err("texture data cut off"))?;

    let block = astc_block(format);
    let size = match block {
        Some((bw, bh)) => width.div_ceil(bw) * height.div_ceil(bh) * 16,
        None if RGBA8.contains(&format) => width * height * 4,
        None => return Err(err(format!("unknown pixel format {format}"))),
    };
    // Plain pixels are padded in front so they start at a multiple of 16.
    // Anything shorter is compressed.
    let unpacked;
    let data = match data.len().checked_sub(t.u32(7)? as usize) {
        Some(padding) => &data[padding..],
        None => {
            unpacked = unzstd(data)?;
            &unpacked
        }
    };
    let data = data
        .get(..size)
        .ok_or_else(|| err("texture has too few pixels"))?;

    let pixels = match block {
        Some((bw, bh)) => {
            let mut out = vec![[0; 4]; width * height];
            let footprint = astc_decode::Footprint::new(bw as u32, bh as u32);
            astc_decode::astc_decode(
                data,
                width as u32,
                height as u32,
                footprint,
                |x, y, pixel| {
                    out[y as usize * width + x as usize] = pixel;
                },
            )?;
            out
        }
        None => data
            .chunks_exact(4)
            .map(|p| [p[0], p[1], p[2], p[3]])
            .collect(),
    };
    Ok(Texture {
        width,
        height,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2 by 1 RGBA texture with 4 bytes of padding before its pixels.
    fn file() -> Vec<u8> {
        let mut table = vec![24, 0, 0, 0]; // root offset
        table.extend([20, 0, 16, 0]); // vtable size, table size
        for field in [0u16, 4, 12, 14, 0, 0, 0, 8] {
            table.extend(field.to_le_bytes());
        }
        table.extend([20, 0, 0, 0, 70, 0, 0, 0, 8, 0, 0, 0, 2, 0, 1, 0]);
        let mut out = (table.len() as u32).to_le_bytes().to_vec();
        out.extend(table);
        out.extend([0; 4]); // no level table
        out.extend([0; 4]);
        out.extend([1, 2, 3, 4, 5, 6, 7, 8]);
        out
    }

    #[test]
    fn skips_padding() {
        let t = decode(&file()).unwrap();
        assert_eq!((t.width, t.height), (2, 1));
        assert_eq!(t.pixels, [[1, 2, 3, 4], [5, 6, 7, 8]]);
    }

    #[test]
    fn cut_off_files_are_errors() {
        let file = file();
        for n in 0..file.len() - 4 {
            assert!(decode(&file[..n]).is_err(), "{n} bytes");
        }
    }
}
