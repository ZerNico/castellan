//! Wraps H.264 pictures as fragmented MP4, the only way browsers play a live
//! stream without a secure connection.

/// Milliseconds.
const SCALE: u32 = 1000;
/// How long a picture may stay, if no other one follows.
const STAYS: u32 = 5000;

/// The codec's name for browsers, like `avc1.42C020`.
pub fn codec(sequence: &[u8]) -> Option<String> {
    let [_, profile, limits, level, ..] = sequence else {
        return None;
    };
    Some(format!("avc1.{profile:02X}{limits:02X}{level:02X}"))
}

/// What comes before the first picture. `sequence` needs four bytes at least.
pub fn start(sequence: &[u8], picture: &[u8], (w, h): (u16, u16)) -> Vec<u8> {
    let matrix = [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000].map(u32::to_be_bytes);
    let matrix = matrix.concat();
    let long = |v: u32| v.to_be_bytes();
    let short = |v: u16| v.to_be_bytes();

    let ftyp = part(b"ftyp", &[b"isom", &long(512), b"isomiso5avc1mp41"]);
    let mvhd = part(
        b"mvhd",
        &[
            &[0; 12],
            &long(SCALE),
            &long(0),
            &long(0x1_0000),
            &short(0x100),
            &[0; 10],
            &matrix,
            &[0; 24],
            &long(2),
        ],
    );
    let tkhd = part(
        b"tkhd",
        &[
            &long(3),
            &[0; 8],
            &long(1),
            &[0; 24],
            &matrix,
            &short(w),
            &[0; 2],
            &short(h),
            &[0; 2],
        ],
    );
    let mdhd = part(
        b"mdhd",
        &[&[0; 12], &long(SCALE), &long(0), &short(0x55c4), &[0; 2]],
    );
    let hdlr = part(b"hdlr", &[&[0; 8], b"vide", &[0; 13]]);
    let vmhd = part(b"vmhd", &[&long(1), &[0; 8]]);
    let url = part(b"url ", &[&long(1)]);
    let dinf = part(b"dinf", &[&part(b"dref", &[&[0; 4], &long(1), &url])]);
    let avcc = part(
        b"avcC",
        &[
            &[1, sequence[1], sequence[2], sequence[3], 0xff, 0xe1],
            &short(sequence.len() as u16),
            sequence,
            &[1],
            &short(picture.len() as u16),
            picture,
        ],
    );
    let avc1 = part(
        b"avc1",
        &[
            &[0; 6],
            &short(1),
            &[0; 16],
            &short(w),
            &short(h),
            &long(0x48_0000),
            &long(0x48_0000),
            &long(0),
            &short(1),
            &[0; 32],
            &short(0x18),
            &short(0xffff),
            &avcc,
        ],
    );
    let stbl = part(
        b"stbl",
        &[
            &part(b"stsd", &[&[0; 4], &long(1), &avc1]),
            &part(b"stts", &[&[0; 8]]),
            &part(b"stsc", &[&[0; 8]]),
            &part(b"stsz", &[&[0; 12]]),
            &part(b"stco", &[&[0; 8]]),
        ],
    );
    let minf = part(b"minf", &[&vmhd, &dinf, &stbl]);
    let mdia = part(b"mdia", &[&mdhd, &hdlr, &minf]);
    let trak = part(b"trak", &[&tkhd, &mdia]);
    let trex = part(b"trex", &[&[0; 4], &long(1), &long(1), &[0; 12]]);
    let mvex = part(b"mvex", &[&trex]);
    [ftyp, part(b"moov", &[&mvhd, &trak, &mvex])].concat()
}

/// One picture, shown `at` milliseconds after the first. `number` counts them.
pub fn picture(number: u32, at: u64, data: &[u8], key: bool) -> Vec<u8> {
    let long = |v: u32| v.to_be_bytes();
    let mfhd = part(b"mfhd", &[&[0; 4], &long(number)]);
    // Places count from the start of this fragment.
    let tfhd = part(b"tfhd", &[&long(0x02_0000), &long(1)]);
    let tfdt = part(b"tfdt", &[&long(0x0100_0000), &at.to_be_bytes()]);
    let flags = if key { 0x0200_0000 } else { 0x0101_0000 };
    let trun = |offset: u32| {
        part(
            b"trun",
            &[
                // With an offset, and a length, size and flags for each picture.
                &long(0x0701),
                &long(1),
                &long(offset),
                &long(STAYS),
                &long(data.len() as u32 + 4),
                &long(flags),
            ],
        )
    };
    let moof = |offset| {
        let traf = part(b"traf", &[&tfhd, &tfdt, &trun(offset)]);
        part(b"moof", &[&mfhd, &traf])
    };
    let size = moof(0).len() as u32;
    let mdat = part(b"mdat", &[&long(data.len() as u32), data]);
    [moof(size + 8), mdat].concat()
}

fn part(name: &[u8; 4], content: &[&[u8]]) -> Vec<u8> {
    let content = content.concat();
    let size = (content.len() + 8) as u32;
    [&size.to_be_bytes(), &name[..], &content].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_codec() {
        assert_eq!(codec(&[0x67, 0x42, 0xc0, 0x1f]).unwrap(), "avc1.42C01F");
        assert_eq!(codec(&[0x67]), None);
    }

    #[test]
    fn a_pictures_data_is_where_it_says() {
        let picture = picture(7, 1234, &[0x65, 1, 2, 3], true);
        let trun = picture.windows(4).position(|w| w == b"trun").unwrap();
        let offset = picture[trun + 12..trun + 16].try_into().unwrap();
        let offset = u32::from_be_bytes(offset) as usize;
        assert_eq!(picture[offset..], [0, 0, 0, 4, 0x65, 1, 2, 3]);
    }
}
