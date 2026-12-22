//! Parses version 6 `.sc` files: shapes (textured triangle strips), clips
//! (animated trees of shapes and other clips) and the names they're exported by.
//! `docs/assets.md` describes the format.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::flat::{Table, Vector, f32_at, u8_at, u16_at, u32_at};
use crate::{Result, err, unzstd};

/// x' = a x + c y + tx, y' = b x + d y + ty, stored as [a, b, c, d, tx, ty].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix(pub [f32; 6]);

impl Matrix {
    pub const IDENTITY: Matrix = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    /// `inner` first, then `self`.
    pub fn then(&self, inner: &Matrix) -> Matrix {
        let (o, i) = (&self.0, &inner.0);
        let (tx, ty) = self.apply(i[4], i[5]);
        Matrix([
            o[0] * i[0] + o[2] * i[1],
            o[1] * i[0] + o[3] * i[1],
            o[0] * i[2] + o[2] * i[3],
            o[1] * i[2] + o[3] * i[3],
            tx,
            ty,
        ])
    }

    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        let m = &self.0;
        (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
    }
}

/// Multiplies red, green, blue and alpha, then adds to red, green and blue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub mul: [f32; 4],
    pub add: [f32; 3],
}

impl Color {
    pub const NONE: Color = Color {
        mul: [1.0; 4],
        add: [0.0; 3],
    };

    /// `inner` first, then `self`.
    pub fn then(&self, inner: &Color) -> Color {
        Color {
            mul: std::array::from_fn(|i| self.mul[i] * inner.mul[i]),
            add: std::array::from_fn(|i| self.mul[i] * inner.add[i] + self.add[i]),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    /// Position on the texture, 0 to 65535.
    pub u: u16,
    pub v: u16,
}

/// A triangle strip on one texture.
#[derive(Clone, Copy)]
pub struct Strip {
    pub texture: usize,
    pub start: usize,
    pub len: usize,
}

pub struct Child {
    pub id: u16,
    pub name: Option<String>,
    pub blend: u8,
}

/// One child drawn in a frame. Matrix and color are None when unchanged.
#[derive(Clone, Copy)]
pub struct Element {
    pub child: u32,
    matrix: u32,
    color: u32,
}

pub struct Clip {
    pub fps: u8,
    pub children: Vec<Child>,
    /// Per frame: first element and count.
    pub frames: Vec<(usize, usize)>,
    bank: usize,
    /// The middle part that stretches when the clip is resized: left, top,
    /// right, bottom. Corners keep their size.
    pub stretch: Option<[f32; 4]>,
}

/// A text field. The game's code or its translations fill in the text.
#[derive(Clone, Debug)]
pub struct TextField {
    pub font: String,
    /// Left, top, right, bottom.
    pub area: [f32; 4],
    pub size: f32,
    pub align: Align,
    /// In the middle of the area, instead of at its top.
    pub centered: bool,
    pub outline: bool,
    pub color: [u8; 3],
    pub outline_color: [u8; 3],
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MaskStep {
    Mask,
    Content,
    End,
}

pub enum Object {
    Shape(Vec<Strip>),
    Clip(Clip),
    Mask(MaskStep),
    Text(TextField),
}

pub enum TextureSource {
    /// Name of a `.sctx` file next to the `.sc` file.
    File(String),
    Embedded(Vec<u8>),
}

struct Bank {
    matrices: Vec<Matrix>,
    colors: Vec<Color>,
}

pub struct Sc {
    pub points: Vec<Point>,
    pub objects: HashMap<u16, Object>,
    pub exports: Vec<(String, u16)>,
    pub textures: Vec<TextureSource>,
    elements: Vec<Element>,
    banks: Vec<Bank>,
}

const NONE: u32 = u32::MAX;

impl Sc {
    pub fn parse(file: &[u8]) -> Result<Sc> {
        if !file.starts_with(b"SC") {
            return Err(err("not an .sc file"));
        }
        let version = u32_at(file, 2)?;
        if version != 6 {
            return Err(err(format!("unsupported .sc version {version}")));
        }
        let size = u32_at(file, 8)? as usize;
        let header = Table::root(
            file.get(12..12 + size)
                .ok_or_else(|| err("header cut off"))?,
        )?;
        let packed = file
            .get(12 + size..12 + size + header.u32(11)? as usize)
            .ok_or_else(|| err("body cut off"))?;
        let body = unzstd(packed)?;

        // Seven size-prefixed buffers: storage, exports, texts, shapes, clips, modifiers, textures.
        let mut parts = Vec::new();
        let mut at = 0;
        while at < body.len() {
            let len = u32_at(&body, at)? as usize;
            parts.push(Table::root(
                body.get(at + 4..at + 4 + len)
                    .ok_or_else(|| err("body part cut off"))?,
            )?);
            at += 4 + len;
        }
        let [storage, exports, texts, shapes, clips, modifiers, textures] = parts
            .try_into()
            .map_err(|_| err("unexpected number of body parts"))?;

        let strings = storage.strings(0)?;
        let mut objects = HashMap::new();
        for s in shapes.tables(0)? {
            objects.insert(s.u16(0)?, Object::Shape(strips(s.vector(1, 16)?)?));
        }
        for (id, field) in text_fields(texts.vector(0, 40)?, &strings)? {
            objects.insert(id, Object::Text(field));
        }
        let areas = storage.vector(3, 16)?;
        let small = storage.vector(4, 2)?.u16s()?;
        let small = elements(
            &small
                .into_iter()
                .map(|v| if v == 0xffff { NONE } else { v.into() })
                .collect::<Vec<_>>(),
        );
        for c in clips.tables(0)? {
            objects.insert(
                c.u16(0)?,
                Object::Clip(clip(&c, &strings, small.len(), areas)?),
            );
        }
        let m = modifiers.vector(0, 4)?;
        for k in 0..m.len {
            let step = match m.buf[m.start + 4 * k + 2] {
                38 => MaskStep::Mask,
                39 => MaskStep::Content,
                40 => MaskStep::End,
                other => return Err(err(format!("unknown modifier {other}"))),
            };
            objects.insert(u16_at(m.buf, m.start + 4 * k)?, Object::Mask(step));
        }

        let elements = [small, elements(&storage.vector(7, 4)?.u32s()?)].concat();
        let units = (header.u32(0)?, header.u32(1)?);
        let banks = storage
            .tables(6)?
            .iter()
            .map(|b| bank(b, units))
            .collect::<Result<Vec<_>>>()?;
        check(&objects, &elements, &banks)?;

        let ids = exports.vector(0, 2)?.u16s()?;
        let names = exports.vector(1, 4)?.u32s()?;
        let exports = ids
            .into_iter()
            .zip(names)
            .filter_map(|(id, n)| Some((strings.get(n as usize)?.clone(), id)));

        Ok(Sc {
            points: points(storage.vector(5, 1)?)?,
            elements,
            banks,
            objects,
            exports: exports.collect(),
            textures: textures
                .tables(0)?
                .iter()
                .map(texture)
                .collect::<Result<_>>()?,
        })
    }

    pub fn find(&self, name: &str) -> Option<u16> {
        self.exports.iter().find(|(n, _)| n == name).map(|e| e.1)
    }

    /// An object and everything inside it at its first frame, one per line.
    pub fn tree(&self, id: u16) -> String {
        fn go(sc: &Sc, id: u16, label: &str, depth: usize, out: &mut String) {
            let indent = "  ".repeat(depth);
            let what = match sc.objects.get(&id) {
                Some(Object::Shape(strips)) => {
                    let points = strips
                        .iter()
                        .flat_map(|s| sc.points.get(s.start..s.start + s.len).unwrap_or(&[]));
                    let mut area = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                    for p in points {
                        area = [
                            area[0].min(p.x),
                            area[1].min(p.y),
                            area[2].max(p.x),
                            area[3].max(p.y),
                        ];
                    }
                    format!("shape {area:.0?}")
                }
                Some(Object::Clip(c)) => format!(
                    "clip, {} frames{}",
                    c.frames.len(),
                    if c.stretch.is_some() {
                        ", stretches"
                    } else {
                        ""
                    }
                ),
                Some(Object::Mask(step)) => format!("{step:?}"),
                Some(Object::Text(t)) => {
                    format!("text {} {} {:?} {:?}", t.font, t.size, t.area, t.color)
                }
                None => "missing".into(),
            };
            out.push_str(&format!("{indent}{id} {what}{label}\n"));
            let Some(Object::Clip(clip)) = sc.objects.get(&id) else {
                return;
            };
            if depth > 32 {
                return;
            }
            for (element, matrix, color) in sc.frame(clip, 0) {
                let Some(child) = clip.children.get(element.child as usize) else {
                    continue;
                };
                let mut label = String::new();
                if let Some(name) = &child.name {
                    label += &format!(" \"{name}\"");
                }
                if matrix != Matrix::IDENTITY {
                    label += &format!(" at {:.2?}", matrix.0);
                }
                if color != Color::NONE {
                    label += &format!(" color {:.2?} + {:.2?}", color.mul, color.add);
                }
                if child.blend > 0 {
                    label += &format!(" blend {}", child.blend);
                }
                go(sc, child.id, &label, depth + 1, out);
            }
        }
        let mut out = String::new();
        go(self, id, "", 0, &mut out);
        out
    }

    /// The elements of a clip's frame, with their matrix and color.
    pub fn frame(
        &self,
        clip: &Clip,
        index: usize,
    ) -> impl Iterator<Item = (&Element, Matrix, Color)> {
        let (start, len) = clip.frames.get(index).copied().unwrap_or((0, 0));
        let elements = self.elements.get(start..start + len).unwrap_or(&[]);
        let bank = self.banks.get(clip.bank);
        elements.iter().map(move |e| {
            let m = bank
                .filter(|_| e.matrix != NONE)
                .and_then(|b| b.matrices.get(e.matrix as usize));
            let c = bank
                .filter(|_| e.color != NONE)
                .and_then(|b| b.colors.get(e.color as usize));
            (
                e,
                m.copied().unwrap_or(Matrix::IDENTITY),
                c.copied().unwrap_or(Color::NONE),
            )
        })
    }
}

fn strips(v: Vector) -> Result<Vec<Strip>> {
    (0..v.len)
        .map(|k| {
            let at = v.start + 16 * k;
            Ok(Strip {
                texture: u32_at(v.buf, at + 4)? as usize,
                len: u32_at(v.buf, at + 8)? as usize,
                start: u32_at(v.buf, at + 12)? as usize,
            })
        })
        .collect()
}

fn text_fields(v: Vector, strings: &[String]) -> Result<Vec<(u16, TextField)>> {
    (0..v.len)
        .map(|k| {
            let at = v.start + 40 * k;
            let mut area = [0.0; 4];
            for (i, side) in area.iter_mut().enumerate() {
                *side = f32::from(u16_at(v.buf, at + 8 + 2 * i)? as i16);
            }
            let align = u8_at(v.buf, at + 33)?;
            // Stored as blue, green, red, alpha.
            let color = |field: usize| -> Result<[u8; 3]> {
                let at = at + field;
                Ok([
                    u8_at(v.buf, at + 2)?,
                    u8_at(v.buf, at + 1)?,
                    u8_at(v.buf, at)?,
                ])
            };
            Ok((
                u16_at(v.buf, at)?,
                TextField {
                    font: strings
                        .get(u32_at(v.buf, at + 4)? as usize)
                        .cloned()
                        .unwrap_or_default(),
                    area,
                    size: u8_at(v.buf, at + 34)?.into(),
                    align: match align & 0xf {
                        1 => Align::Right,
                        2 | 3 => Align::Center,
                        _ => Align::Left,
                    },
                    centered: align & 0x10 != 0,
                    outline: u8_at(v.buf, at + 32)? & 0x20 != 0,
                    color: color(16)?,
                    outline_color: color(20)?,
                },
            ))
        })
        .collect()
}

/// `small` is how many elements with 2 byte values come before those with 4.
fn clip(t: &Table, strings: &[String], small: usize, areas: Vector) -> Result<Clip> {
    let ids = t.vector(5, 2)?.u16s()?;
    let names = t.vector(6, 4)?.u32s()?;
    let blends = t.vector(7, 1)?;
    let children = ids.iter().enumerate().map(|(k, &id)| Child {
        id,
        name: names
            .get(k)
            .and_then(|&n| strings.get(n as usize))
            .filter(|s| !s.is_empty())
            .cloned(),
        blend: blends.bytes().get(k).copied().unwrap_or(0),
    });
    // Counted in single values, three per element.
    let mut start = if t.has(13)? {
        small + t.u32(13)? as usize / 3
    } else {
        t.u32(9)? as usize / 3
    };
    let counts = t.vector(8, 8)?;
    let mut frames = Vec::with_capacity(counts.len);
    for k in 0..counts.len {
        let n = u32_at(counts.buf, counts.start + 8 * k)? as usize;
        frames.push((start, n));
        start += n;
    }
    let stretch = if t.has(11)? {
        let k = t.u32(11)? as usize;
        if k >= areas.len {
            return Err(err("clip refers to a missing stretch area"));
        }
        let mut area = [0.0; 4];
        for (i, side) in area.iter_mut().enumerate() {
            *side = f32_at(areas.buf, areas.start + 16 * k + 4 * i)?;
        }
        Some(area)
    } else {
        None
    };
    Ok(Clip {
        fps: t.u8(2)?.max(1),
        children: children.collect(),
        frames,
        bank: t.u32(10)? as usize,
        stretch,
    })
}

fn points(v: Vector) -> Result<Vec<Point>> {
    // Stored as bytes: 12 per point.
    (0..v.len / 12)
        .map(|k| {
            let at = v.start + 12 * k;
            Ok(Point {
                x: f32_at(v.buf, at)?,
                y: f32_at(v.buf, at + 4)?,
                u: u16_at(v.buf, at + 8)?,
                v: u16_at(v.buf, at + 10)?,
            })
        })
        .collect()
}

fn elements(values: &[u32]) -> Vec<Element> {
    values
        .chunks_exact(3)
        .map(|e| Element {
            child: e[0],
            matrix: e[1],
            color: e[2],
        })
        .collect()
}

/// Every matrix, color and frame a clip refers to must exist.
fn check(objects: &HashMap<u16, Object>, elements: &[Element], banks: &[Bank]) -> Result<()> {
    let known = |index: u32, len: usize| index == NONE || (index as usize) < len;
    for (id, object) in objects {
        let Object::Clip(clip) = object else { continue };
        for &(start, len) in &clip.frames {
            let frame = elements.get(start..start + len);
            let bank = banks.get(clip.bank).filter(|b| {
                frame.is_some_and(|f| {
                    f.iter().all(|e| {
                        known(e.matrix, b.matrices.len()) && known(e.color, b.colors.len())
                    })
                })
            });
            if len > 0 && bank.is_none() {
                return Err(err(format!(
                    "clip {id} refers to a missing matrix or color"
                )));
            }
        }
    }
    Ok(())
}

/// Matrices are floats, or small integers in the units the file's header names.
fn bank(t: &Table, units: (u32, u32)) -> Result<Bank> {
    let (m, small, c) = (t.vector(0, 24)?, t.vector(2, 12)?, t.vector(1, 7)?);
    let matrix = |k: usize| -> Result<Matrix> {
        let mut out = [0.0; 6];
        for (i, v) in out.iter_mut().enumerate() {
            *v = f32_at(m.buf, m.start + 24 * k + 4 * i)?;
        }
        Ok(Matrix(out))
    };
    let small_matrix = |k: usize| -> Result<Matrix> {
        let mut out = [0.0; 6];
        for (i, v) in out.iter_mut().enumerate() {
            let unit = if i < 4 { 1024.0 } else { 20.0 };
            *v = f32::from(u16_at(small.buf, small.start + 12 * k + 2 * i)? as i16) / unit;
        }
        Ok(Matrix(out))
    };
    if small.len > 0 && (units != (2, 3) || m.len > 0) {
        return Err(err(format!("unknown matrix units {units:?}")));
    }
    let color = |c: &[u8]| Color {
        mul: std::array::from_fn(|i| f32::from(c[i]) / 255.0),
        add: std::array::from_fn(|i| f32::from(c[4 + i]) / 255.0),
    };
    Ok(Bank {
        matrices: (0..m.len)
            .map(matrix)
            .chain((0..small.len).map(small_matrix))
            .collect::<Result<_>>()?,
        colors: c.buf[c.start..c.start + 7 * c.len]
            .chunks_exact(7)
            .map(color)
            .collect(),
    })
}

fn texture(t: &Table) -> Result<TextureSource> {
    // Field 0 is an optional low resolution version, field 1 the full one.
    let full = t.table(1)?.ok_or_else(|| err("texture without data"))?;
    let data = full.vector(4, 1)?;
    if data.len > 0 {
        return Ok(TextureSource::Embedded(data.bytes().to_vec()));
    }
    full.string(5)?
        .map(TextureSource::File)
        .ok_or_else(|| err("texture without data or file"))
}
