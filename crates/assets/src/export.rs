//! Turns exported clips into image files.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::BufWriter;
use std::path::Path;
use std::sync::OnceLock;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::render::{self, Pose, Rect, Step};
use crate::sc::{Align, Object, Sc, TextureSource};
use crate::store::Store;
use crate::texture::{self, Texture};
use crate::{Result, err};

#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    pub name: String,
    pub file: String,
    pub frames: usize,
    pub width: usize,
    pub height: usize,
    /// Pixel position of the clip's (0, 0) in the image. Can be outside of it.
    pub origin_x: i32,
    pub origin_y: i32,
    /// Image pixels per unit of the clip.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub scale: u16,
    /// Something was drawn outside the allowed area and cut off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub clipped: bool,
    /// Text fields in any of the frames.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<Text>,
}

fn one() -> u16 {
    1
}

fn is_one(scale: &u16) -> bool {
    *scale == 1
}

/// Where the game writes text. It isn't part of the image.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Text {
    pub name: String,
    pub font: String,
    pub size: f32,
    /// Left, top, right, bottom, from the clip's (0, 0).
    pub area: [f32; 4],
    pub align: Align,
    /// In the middle of the area, instead of at its top.
    pub centered: bool,
    pub outline: bool,
    pub color: [u8; 3],
    #[serde(default)]
    pub outline_color: [u8; 3],
}

pub struct Options<'a> {
    pub frames: usize,
    pub area: Rect,
    pub pose: &'a Pose,
    /// Image pixels per unit.
    pub scale: u16,
}

/// A parsed `.sc` file. Its textures are read when first used.
pub struct Art<'a> {
    pub sc: Sc,
    path: String,
    store: &'a Store<'a>,
    textures: Vec<OnceLock<std::result::Result<Texture, String>>>,
}

impl<'a> Art<'a> {
    pub fn open(path: &str, store: &'a Store<'a>) -> Result<Art<'a>> {
        let sc = Sc::parse(&store.read(path)?).map_err(|e| err(format!("{path}: {e}")))?;
        let textures = sc.textures.iter().map(|_| OnceLock::new()).collect();
        Ok(Art {
            sc,
            path: path.to_string(),
            store,
            textures,
        })
    }

    /// Game path of a texture's file. None if it's inside the `.sc` file.
    pub fn texture_file(&self, i: usize) -> Option<String> {
        let Some(TextureSource::File(name)) = self.sc.textures.get(i) else {
            return None;
        };
        // They're in the same folder.
        Some(
            self.path
                .rsplit_once('/')
                .map_or(name.clone(), |(folder, _)| format!("{folder}/{name}")),
        )
    }

    fn texture(&self, i: usize) -> Result<&Texture> {
        let cell = self
            .textures
            .get(i)
            .ok_or_else(|| err(format!("no texture {i}")))?;
        let decode = || match (&self.sc.textures[i], self.texture_file(i)) {
            (_, Some(path)) => texture::decode(&self.store.read(&path)?),
            (TextureSource::Embedded(data), _) => texture::decode(data),
            _ => unreachable!("textures are files or embedded"),
        };
        cell.get_or_init(|| decode().map_err(|e| e.to_string()))
            .as_ref()
            .map_err(|e| err(format!("texture {i}: {e}")))
    }

    /// The textures needed to draw an object.
    pub fn textures_of(&self, id: u16, options: &Options) -> HashSet<usize> {
        let mut used = HashSet::new();
        for steps in frames(&self.sc, id, options).1 {
            render::textures(&steps, &mut |t| _ = used.insert(t));
        }
        used
    }
}

/// How many frames an object's timeline has, and the draw steps of those to export.
fn frames(sc: &Sc, id: u16, options: &Options) -> (usize, Vec<Vec<Step>>) {
    let total = render::length(sc, id, options.pose);
    let count = total.min(options.frames.max(1));
    (
        total,
        (0..count)
            .map(|i| render::steps(sc, id, i * total / count, options.pose, options.scale))
            .collect(),
    )
}

fn texts(sc: &Sc, id: u16, options: &Options) -> Vec<Text> {
    let mut out = Vec::new();
    for steps in frames(sc, id, options).1 {
        render::texts(&steps, &mut |name, field, matrix| {
            let [x0, y0, x1, y1] = field.area;
            let ((x0, y0), (x1, y1)) = (matrix.apply(x0, y0), matrix.apply(x1, y1));
            let scale = f32::from(options.scale);
            let text = Text {
                name: name.into(),
                font: field.font.clone(),
                size: field.size * matrix.0[2].hypot(matrix.0[3]) / scale,
                area: [x0, y0, x1, y1].map(|v| v / scale),
                align: field.align,
                centered: field.centered,
                outline: field.outline,
                color: field.color,
                outline_color: field.outline_color,
            };
            if !out.contains(&text) {
                out.push(text);
            }
        });
    }
    out
}

struct Image {
    /// Area the image covers, in clip coordinates.
    rect: Rect,
    frames: Vec<Vec<u8>>,
    /// How long each frame shows, in milliseconds.
    delay: u16,
    clipped: bool,
}

/// What an object that draws nothing looks like.
fn blank(clipped: bool) -> Image {
    Image {
        rect: Rect {
            x0: 0,
            y0: 0,
            x1: 1,
            y1: 1,
        },
        frames: vec![vec![0; 4]],
        delay: 0,
        clipped,
    }
}

fn image(art: &Art, id: u16, options: &Options) -> Result<Image> {
    let sc = &art.sc;
    let (total, steps) = frames(sc, id, options);

    let full = steps.iter().fold(Rect::EMPTY, |all, s| {
        let b = render::bounds(sc, s);
        if b.is_empty() { all } else { all.union(&b) }
    });
    let rect = full.intersect(&options.area.scaled(options.scale));
    if rect.is_empty() {
        return Ok(blank(!full.is_empty()));
    }
    let mut used = HashSet::new();
    steps
        .iter()
        .for_each(|s| render::textures(s, &mut |t| _ = used.insert(t)));
    let mut textures = vec![None; sc.textures.len()];
    for t in used {
        *textures
            .get_mut(t)
            .ok_or_else(|| err(format!("no texture {t}")))? = Some(art.texture(t)?);
    }

    let mut frames: Vec<Vec<u8>> = Vec::new();
    for s in &steps {
        let frame = render::draw(sc, &textures, s, rect);
        if !frames.contains(&frame) {
            frames.push(frame);
        }
    }
    let fps = match sc.objects.get(&id) {
        Some(Object::Clip(c)) => usize::from(c.fps),
        _ => 24,
    };
    let delay = (1000 * total / fps / frames.len()).min(usize::from(u16::MAX)) as u16;

    // Cut off the empty border.
    let visible = frames
        .iter()
        .fold(Rect::EMPTY, |r, f| r.union(&visible(f, rect)));
    let clipped = rect != full;
    if visible.is_empty() {
        return Ok(blank(clipped));
    }
    let frames = frames.into_iter().map(|f| crop(f, rect, visible)).collect();
    Ok(Image {
        rect: visible,
        frames,
        delay,
        clipped,
    })
}

/// The part of an image covering `rect` that isn't fully transparent.
fn visible(frame: &[u8], rect: Rect) -> Rect {
    let mut r = Rect::EMPTY;
    for (y, row) in (rect.y0..).zip(frame.chunks_exact(rect.width() * 4)) {
        let seen = |p: &[u8]| p[3] > 0;
        let Some(first) = row.chunks_exact(4).position(seen) else {
            continue;
        };
        let last = row.chunks_exact(4).rposition(seen).unwrap_or(first);
        r = r.union(&Rect {
            x0: rect.x0 + first as i32,
            y0: y,
            x1: rect.x0 + last as i32 + 1,
            y1: y + 1,
        });
    }
    r
}

fn crop(frame: Vec<u8>, from: Rect, to: Rect) -> Vec<u8> {
    if from == to {
        return frame;
    }
    let left = (to.x0 - from.x0) as usize * 4;
    let rows = frame
        .chunks_exact(from.width() * 4)
        .skip((to.y0 - from.y0) as usize)
        .take(to.height());
    rows.flat_map(|row| &row[left..left + to.width() * 4])
        .copied()
        .collect()
}

/// Writes a PNG, animated if there are several frames.
/// A texture as a PNG file.
pub fn png(texture: &Texture) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, texture.width as u32, texture.height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()?
        .write_image_data(&texture.pixels.concat())?;
    Ok(out)
}

fn write_png(path: &Path, image: &Image) -> Result<()> {
    let file = BufWriter::new(fs::File::create(path)?);
    let mut encoder =
        png::Encoder::new(file, image.rect.width() as u32, image.rect.height() as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    if image.frames.len() > 1 {
        encoder.set_animated(image.frames.len() as u32, 0)?;
        encoder.set_frame_delay(image.delay, 1000)?;
        encoder.set_blend_op(png::BlendOp::Source)?;
    }
    let mut writer = encoder.write_header()?;
    for frame in &image.frames {
        writer.write_image_data(frame)?;
    }
    Ok(writer.finish()?)
}

/// Exports objects into `dir`, each to its own file. Names of the same object share one.
pub fn export(
    art: &Art,
    names: &[(String, u16)],
    options: &Options,
    dir: &Path,
) -> Result<Vec<Entry>> {
    let mut clips: Vec<(u16, Vec<&str>)> = Vec::new();
    let mut seen: HashMap<u16, usize> = HashMap::new();
    for (name, id) in names {
        let at = *seen.entry(*id).or_insert(clips.len());
        if at == clips.len() {
            clips.push((*id, Vec::new()));
        }
        clips[at].1.push(name);
    }
    // File systems that ignore case would mix up names like "Rock" and "rock".
    let mut taken = HashSet::new();
    let files: Vec<String> = clips
        .iter()
        .map(|(id, names)| {
            let name = names[0].replace(['/', '\\', ':'], "_");
            if taken.insert(name.to_lowercase()) {
                format!("{name}.png")
            } else {
                format!("{name}~{id}.png")
            }
        })
        .collect();

    let done = clips
        .par_iter()
        .zip(&files)
        .map(|((id, names), file)| -> Result<Vec<Entry>> {
            let context = |e| err(format!("{}: {e}", names[0]));
            let image = image(art, *id, options).map_err(context)?;
            write_png(&dir.join(file), &image).map_err(context)?;
            let texts = texts(&art.sc, *id, options);
            let entry = |name: &&str| Entry {
                name: name.to_string(),
                file: file.clone(),
                frames: image.frames.len(),
                width: image.rect.width(),
                height: image.rect.height(),
                origin_x: -image.rect.x0,
                origin_y: -image.rect.y0,
                scale: options.scale,
                clipped: image.clipped,
                texts: texts.clone(),
            };
            Ok(names.iter().map(entry).collect())
        });
    Ok(done.collect::<Result<Vec<_>>>()?.concat())
}
