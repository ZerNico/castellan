//! Reads `data/assetdata.scindex`, the game's own list of which attachment
//! holds which `.sc` and `.sctx` file.
//!
//! Layout: a version and a bundle id, the number of assets (twice), a 16 byte
//! id per asset, an optional name per asset, then groups of assets by kind.
//! Every asset in a group has a small FlatBuffers table.

use std::collections::HashMap;

use crate::flat::{Table, u8_at, u32_at};
use crate::{Result, err};

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn u32(&mut self) -> Result<usize> {
        self.at += 4;
        Ok(u32_at(self.data, self.at - 4)? as usize)
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self
            .at
            .checked_add(len)
            .ok_or_else(|| err("asset index cut off"))?;
        let out = self
            .data
            .get(self.at..end)
            .ok_or_else(|| err("asset index cut off"))?;
        self.at = end;
        Ok(out)
    }
}

/// Attachment names (32 hex digits) by file path, like `sc/buildings.sc`.
pub fn attachments(data: &[u8]) -> Result<HashMap<String, String>> {
    if u32_at(data, 0)? != 1 {
        return Err(err("unknown asset index version"));
    }
    let mut r = Reader { data, at: 20 };
    let count = r.u32()?;
    r.at += 4;
    r.take(count.saturating_mul(16))?;
    for _ in 0..count {
        r.at += 1;
        if u8_at(data, r.at - 1)? != 0 {
            let len = r.u32()?;
            r.take(len)?;
        }
    }

    let mut textures = HashMap::new();
    let mut files = Vec::new();
    for _ in 0..r.u32()? {
        let len = r.u32()?;
        let kind = r.take(len)?;
        for _ in 0..r.u32()? {
            let asset = r.u32()?;
            r.take(8)?;
            let size = r.u32()?;
            let entry = r.take(size)?;
            // Padding for alignment with its length in front, which can be anything. Then 8 bytes,
            // and the table.
            let table = (usize::from(u8_at(entry, 0)?) + 1 + 8).min(entry.len());
            match kind {
                b"swf-texture" => {
                    _ = textures.insert(asset, id(&Table::root(&entry[table..])?, 0)?)
                }
                b"swf" => files.push(Table::root(&entry[table..])?),
                _ => {}
            }
        }
    }

    let mut out = HashMap::new();
    for file in files {
        let path = file
            .string(0)?
            .ok_or_else(|| err("unnamed file in the asset index"))?;
        let folder = path
            .rsplit_once('/')
            .map_or(String::new(), |p| format!("{}/", p.0));
        for texture in file.tables(2)? {
            let name = texture
                .string(0)?
                .ok_or_else(|| err("unnamed texture in the asset index"))?;
            if let Some(Some(id)) = textures.get(&(texture.u32(1)? as usize)) {
                out.insert(format!("{folder}{name}"), id.clone());
            }
        }
        if let Some(id) = id(&file, 1)? {
            out.insert(path, id);
        }
    }
    Ok(out)
}

/// An attachment id, stored as two 8 byte halves.
fn id(t: &Table, field: usize) -> Result<Option<String>> {
    let Some(halves) = t.table(field)? else {
        return Ok(None);
    };
    let bytes = [halves.bytes8(1)?, halves.bytes8(0)?].concat();
    Ok(Some(bytes.iter().map(|b| format!("{b:02x}")).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        [&(s.len() as u32).to_le_bytes(), s.as_bytes()].concat()
    }

    /// Wraps a FlatBuffers table like the index does, with four bytes of padding that say nothing.
    fn entry(asset: u32, table: &[u8]) -> Vec<u8> {
        let mut out = asset.to_le_bytes().to_vec();
        out.extend([0; 8]);
        out.extend((table.len() as u32 + 13).to_le_bytes());
        out.extend([4, 9, 9, 9, 9]);
        out.extend([0; 8]);
        out.extend(table);
        out
    }

    #[test]
    fn finds_attachments_by_path() {
        // A table at 12 with two fields: the path at 24 and the id table at 44.
        let mut table = vec![
            12, 0, 0, 0, 8, 0, 12, 0, 4, 0, 8, 0, 8, 0, 0, 0, 8, 0, 0, 0, 24, 0, 0, 0,
        ];
        table.extend(text("sc/a.sc"));
        table.push(0);
        table.extend([8, 0, 20, 0, 12, 0, 4, 0, 8, 0, 0, 0]);
        table.extend(1..=16);
        let mut data = 1u32.to_le_bytes().to_vec();
        data.extend([0; 16]);
        data.extend([1, 0, 0, 0, 1, 0, 0, 0]);
        data.extend([0; 16]);
        data.push(1);
        data.extend(text("sc/a.sc"));
        data.extend([1, 0, 0, 0]);
        data.extend(text("swf"));
        data.extend([1, 0, 0, 0]);
        data.extend(entry(0, &table));

        let found = attachments(&data).unwrap();
        assert_eq!(found["sc/a.sc"], "0102030405060708090a0b0c0d0e0f10");
        for n in 0..data.len() {
            assert!(attachments(&data[..n]).is_err(), "{n} bytes");
        }
    }
}
