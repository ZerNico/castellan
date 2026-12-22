//! The game's data tables: signed, LZMA compressed CSV files.

use std::collections::HashMap;
use std::io::Cursor;

use lzma_rs::decompress::{Options, UnpackedSize};

use crate::flat::u32_at;
use crate::{Result, err};

const SIGNATURE: usize = 4 + 64;

/// Plain CSV text of a table file.
pub fn decode(file: &[u8]) -> Result<Vec<u8>> {
    let data = if file.starts_with(b"Sig:") {
        file.get(SIGNATURE..).unwrap_or(&[])
    } else {
        file
    };
    // LZMA's usual properties byte. Anything else is already plain text.
    if data.first() != Some(&0x5d) {
        return Ok(data.to_vec());
    }
    // Five property bytes, then the size in 4 bytes instead of LZMA's usual 8.
    let size = u32_at(data, 5)?;
    let mut input = Cursor::new([&data[..5], &data[9..]].concat());
    let options = Options {
        unpacked_size: UnpackedSize::UseProvided(Some(size.into())),
        ..Options::default()
    };
    let mut out = Vec::with_capacity(size as usize);
    lzma_rs::lzma_decompress_with_options(&mut input, &mut out, &options)
        .map_err(|e| err(format!("{e:?}")))?;
    Ok(out)
}

pub type Row = HashMap<String, String>;

/// The rows of a table, without the row of types. Rows without a name continue
/// the thing above, like its next level, and repeat its values where they're
/// blank. Cells that are blank even then are left out.
pub fn rows(text: &[u8]) -> Result<Vec<Row>> {
    let mut reader = csv::ReaderBuilder::new().flexible(true).from_reader(text);
    let head = reader.headers()?.clone();
    let mut out: Vec<Row> = Vec::new();
    for record in reader.records().skip(1) {
        let record = record?;
        let named = record.get(0).is_some_and(|name| !name.is_empty());
        let mut row = if named {
            Row::new()
        } else {
            out.last().cloned().unwrap_or_default()
        };
        let cells = head.iter().zip(&record).filter(|(_, v)| !v.is_empty());
        row.extend(cells.map(|(k, v)| (k.to_string(), v.to_string())));
        out.push(row);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &[u8] = b"Name,Width,Level\nString,int,int\nHut,2,1\n,,2\nCamp,,1\n";

    #[test]
    fn decodes_signed_tables() {
        let mut lzma = Vec::new();
        lzma_rs::lzma_compress(&mut Cursor::new(TEXT), &mut lzma).unwrap();
        let mut file = b"Sig:".to_vec();
        file.extend([7; 64]);
        file.extend(&lzma[..5]);
        file.extend((TEXT.len() as u32).to_le_bytes());
        file.extend(&lzma[13..]);
        assert_eq!(decode(&file).unwrap(), TEXT);
        assert_eq!(decode(TEXT).unwrap(), TEXT);
        assert!(decode(&file[..70]).is_err());
    }

    #[test]
    fn unnamed_rows_repeat_values() {
        let rows = rows(TEXT).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(
            (&*rows[1]["Name"], &*rows[1]["Width"], &*rows[1]["Level"]),
            ("Hut", "2", "2")
        );
        assert!(!rows[2].contains_key("Width"));
    }
}
