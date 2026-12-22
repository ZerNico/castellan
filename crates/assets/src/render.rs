//! Draws clips: flattens the tree of a frame into draw steps, then rasterizes
//! the textured triangles into a floating point canvas.

use rayon::prelude::*;

use crate::sc::{Color, MaskStep, Matrix, Object, Point, Sc, Strip, TextField};
use crate::texture::Texture;

/// What the game's code does to named child clips.
#[derive(Clone, Default, Debug)]
pub struct Pose {
    /// Child clips held at a point of their timeline, 0 to 1.
    pub pin: Vec<(String, f64)>,
    /// Child clips that aren't drawn.
    pub hide: Vec<String>,
}

impl Pose {
    fn pinned(&self, name: Option<&str>) -> Option<f64> {
        self.pin
            .iter()
            .find(|p| Some(p.0.as_str()) == name)
            .map(|p| p.1)
    }

    fn hides(&self, name: Option<&str>) -> bool {
        self.hide.iter().any(|h| Some(h.as_str()) == name)
    }
}

pub enum Step {
    Draw {
        strip: Strip,
        matrix: Matrix,
        color: Color,
        blend: Blend,
        stretch: Option<Stretch>,
    },
    /// Not drawn, but its place is exported.
    Text {
        name: String,
        field: TextField,
        matrix: Matrix,
    },
    /// Draws `content` only where `mask` is.
    Masked { mask: Vec<Step>, content: Vec<Step> },
}

/// Moves the points of a resized clip so only its middle part stretches.
#[derive(Clone, Copy)]
pub struct Stretch {
    /// Per axis: the clip's edges and those of its middle part, in order, and where they go.
    from: [[f32; 4]; 2],
    to: [[f32; 4]; 2],
}

impl Stretch {
    /// `area` is the middle part, `scale` how much the clip is resized.
    fn new(points: impl Iterator<Item = Point>, area: [f32; 4], scale: [f32; 2]) -> Stretch {
        let mut edges = [[f32::INFINITY, f32::NEG_INFINITY]; 2];
        for p in points {
            for (e, v) in edges.iter_mut().zip([p.x, p.y]) {
                *e = [e[0].min(v), e[1].max(v)];
            }
        }
        let from: [[f32; 4]; 2] =
            std::array::from_fn(|i| [edges[i][0], area[i], area[i + 2], edges[i][1]]);
        let to = std::array::from_fn(|i| {
            let [a, b, c, d] = from[i];
            // The matrix scales everything afterwards, so corners shrink by as much
            // before. They get smaller if there's no room for both.
            let corners = (b - a) + (d - c);
            let k = (1.0 / scale[i]).min((d - a) / corners.max(1e-3));
            [a, a + (b - a) * k, d - (d - c) * k, d]
        });
        Stretch { from, to }
    }

    fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        let axis = |i: usize, v: f32| {
            let (from, to) = (&self.from[i], &self.to[i]);
            let k = (1..3).find(|&k| v <= from[k]).unwrap_or(3);
            let size = from[k] - from[k - 1];
            if size <= 0.0 {
                return to[k];
            }
            to[k - 1] + (v - from[k - 1]) / size * (to[k] - to[k - 1])
        };
        (axis(0, x), axis(1, y))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Blend {
    Normal,
    Multiply,
    Screen,
    Add,
}

/// Blend modes are numbered like in SWF files. The game's files only use these four.
fn blend(mode: u8) -> Blend {
    match mode & 0x3f {
        3 => Blend::Multiply,
        4 => Blend::Screen,
        8 => Blend::Add,
        _ => Blend::Normal,
    }
}

/// Pixels from (x0, y0) up to, not including, (x1, y1). The clip's origin is (0, 0).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub const EMPTY: Rect = Rect {
        x0: i32::MAX,
        y0: i32::MAX,
        x1: i32::MIN,
        y1: i32::MIN,
    };

    pub fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    pub fn scaled(&self, scale: u16) -> Rect {
        let scale = i32::from(scale);
        Rect {
            x0: self.x0 * scale,
            y0: self.y0 * scale,
            x1: self.x1 * scale,
            y1: self.y1 * scale,
        }
    }

    pub fn width(&self) -> usize {
        if self.is_empty() {
            0
        } else {
            (self.x1 - self.x0) as usize
        }
    }

    pub fn height(&self) -> usize {
        if self.is_empty() {
            0
        } else {
            (self.y1 - self.y0) as usize
        }
    }

    pub fn union(&self, o: &Rect) -> Rect {
        Rect {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }

    pub fn intersect(&self, o: &Rect) -> Rect {
        Rect {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        }
    }
}

const MAX_DEPTH: usize = 32;

/// The number of frames until an object repeats: its own, or for a clip that
/// only wraps others, the longest child's.
pub fn length(sc: &Sc, id: u16, pose: &Pose) -> usize {
    fn go(sc: &Sc, id: u16, pose: &Pose, depth: usize) -> usize {
        let Some(Object::Clip(clip)) = sc.objects.get(&id) else {
            return 1;
        };
        if clip.frames.len() > 1 || depth > MAX_DEPTH {
            return clip.frames.len().max(1);
        }
        let moving = clip.children.iter().filter(|c| {
            let name = c.name.as_deref();
            !pose.hides(name) && pose.pinned(name).is_none()
        });
        moving
            .map(|c| go(sc, c.id, pose, depth + 1))
            .max()
            .unwrap_or(1)
    }
    go(sc, id, pose, 0)
}

/// Whether the pose changes anything about an object.
pub fn is_posed(sc: &Sc, id: u16, pose: &Pose) -> bool {
    fn go(sc: &Sc, id: u16, pose: &Pose, depth: usize) -> bool {
        let Some(Object::Clip(clip)) = sc.objects.get(&id) else {
            return false;
        };
        let changed = |name| pose.hides(name) || pose.pinned(name).is_some();
        depth < MAX_DEPTH
            && clip
                .children
                .iter()
                .any(|c| changed(c.name.as_deref()) || go(sc, c.id, pose, depth + 1))
    }
    go(sc, id, pose, 0)
}

/// The draw steps of an object `time` frames after it appeared.
pub fn steps(sc: &Sc, id: u16, time: usize, pose: &Pose, scale: u16) -> Vec<Step> {
    let mut out = Vec::new();
    let scale = f32::from(scale);
    let place = Place {
        matrix: Matrix([scale, 0.0, 0.0, scale, 0.0, 0.0]),
        color: Color::NONE,
        blend: Blend::Normal,
        scale: [1.0; 2],
        stretch: None,
    };
    flatten(sc, id, time, None, pose, place, 0, &mut out);
    out
}

#[derive(Clone, Copy)]
struct Place {
    matrix: Matrix,
    color: Color,
    blend: Blend,
    /// How much the innermost clip was resized by the clip it's in.
    scale: [f32; 2],
    /// The stretching part of the clip a shape is directly in.
    stretch: Option<[f32; 4]>,
}

/// `held` is the frame a pinned clip stays at. The clips inside it still move.
#[allow(clippy::too_many_arguments)]
fn flatten(
    sc: &Sc,
    id: u16,
    time: usize,
    held: Option<usize>,
    pose: &Pose,
    place: Place,
    depth: usize,
    out: &mut Vec<Step>,
) {
    if depth > MAX_DEPTH || place.color.mul[3] <= 0.0 {
        return;
    }
    let clip = match sc.objects.get(&id) {
        Some(Object::Shape(strips)) => {
            let Place {
                matrix,
                color,
                blend,
                scale,
                stretch,
            } = place;
            let points = strips
                .iter()
                .flat_map(|s| sc.points.get(s.start..s.start + s.len).unwrap_or(&[]));
            let stretch = stretch
                .filter(|_| scale[0] > 0.0 && scale[1] > 0.0)
                .map(|area| Stretch::new(points.copied(), area, scale));
            out.extend(strips.iter().map(|&strip| Step::Draw {
                strip,
                matrix,
                color,
                blend,
                stretch,
            }));
            return;
        }
        Some(Object::Clip(clip)) if !clip.frames.is_empty() => clip,
        // Unknown objects aren't drawn.
        _ => return,
    };
    // Masks being built: the mask, its content, and whether the content has started.
    let mut masks: Vec<(Vec<Step>, Vec<Step>, bool)> = Vec::new();
    for (element, matrix, color) in sc.frame(clip, held.unwrap_or(time % clip.frames.len())) {
        let Some(child) = clip.children.get(element.child as usize) else {
            continue;
        };
        if let Some(Object::Mask(step)) = sc.objects.get(&child.id) {
            match step {
                MaskStep::Mask => masks.push((Vec::new(), Vec::new(), false)),
                MaskStep::Content => {
                    if let Some(m) = masks.last_mut() {
                        m.2 = true;
                    }
                }
                MaskStep::End => {
                    if let Some((mask, content, _)) = masks.pop() {
                        target(&mut masks, out).push(Step::Masked { mask, content });
                    }
                }
            }
            continue;
        }
        let name = child.name.as_deref();
        if pose.hides(name) {
            continue;
        }
        if let Some(Object::Text(field)) = sc.objects.get(&child.id) {
            if let Some(name) = name {
                target(&mut masks, out).push(Step::Text {
                    name: name.to_string(),
                    field: field.clone(),
                    matrix: place.matrix.then(&matrix),
                });
            }
            continue;
        }
        let held = pose
            .pinned(name)
            .and_then(|at| match sc.objects.get(&child.id) {
                Some(Object::Clip(c)) => Some(
                    ((at * c.frames.len() as f64) as usize).min(c.frames.len().saturating_sub(1)),
                ),
                _ => None,
            });
        let own = blend(child.blend);
        let place = Place {
            matrix: place.matrix.then(&matrix),
            color: place.color.then(&color),
            blend: if own == Blend::Normal {
                place.blend
            } else {
                own
            },
            // Shapes sit unscaled in the clip that stretches them.
            scale: if clip.stretch.is_some() {
                place.scale
            } else {
                let m = matrix.0;
                [m[0].hypot(m[1]), m[2].hypot(m[3])]
            },
            stretch: clip.stretch,
        };
        flatten(
            sc,
            child.id,
            time,
            held,
            pose,
            place,
            depth + 1,
            target(&mut masks, out),
        );
    }
    while let Some((mask, content, _)) = masks.pop() {
        target(&mut masks, out).push(Step::Masked { mask, content });
    }
}

/// Where the next step goes: into the innermost open mask, or the frame itself.
fn target<'a>(
    masks: &'a mut [(Vec<Step>, Vec<Step>, bool)],
    out: &'a mut Vec<Step>,
) -> &'a mut Vec<Step> {
    match masks.last_mut() {
        Some(m) if m.2 => &mut m.1,
        Some(m) => &mut m.0,
        None => out,
    }
}

/// Where a point ends up.
fn place(p: &Point, matrix: &Matrix, stretch: &Option<Stretch>) -> (f32, f32) {
    let (x, y) = stretch.map_or((p.x, p.y), |s| s.apply(p.x, p.y));
    matrix.apply(x, y)
}

/// Calls `f` with every named text field.
pub fn texts(steps: &[Step], f: &mut impl FnMut(&str, &TextField, &Matrix)) {
    for step in steps {
        match step {
            Step::Text {
                name,
                field,
                matrix,
            } => f(name, field, matrix),
            Step::Masked { content, .. } => texts(content, f),
            Step::Draw { .. } => {}
        }
    }
}

/// The pixels the steps can touch.
pub fn bounds(sc: &Sc, steps: &[Step]) -> Rect {
    steps.iter().fold(Rect::EMPTY, |all, step| match step {
        Step::Text { .. } => all,
        Step::Draw {
            strip,
            matrix,
            stretch,
            ..
        } => {
            let mut r = Rect::EMPTY;
            for p in sc
                .points
                .get(strip.start..strip.start + strip.len)
                .unwrap_or(&[])
            {
                let (x, y) = place(p, matrix, stretch);
                let (x0, y0) = (x.floor() as i32, y.floor() as i32);
                r = r.union(&Rect {
                    x0,
                    y0,
                    x1: x.ceil() as i32,
                    y1: y.ceil() as i32,
                });
            }
            if r.is_empty() { all } else { all.union(&r) }
        }
        Step::Masked { mask, content } => {
            let r = bounds(sc, mask).intersect(&bounds(sc, content));
            if r.is_empty() { all } else { all.union(&r) }
        }
    })
}

/// Calls `f` with every texture index the steps use.
pub fn textures(steps: &[Step], f: &mut impl FnMut(usize)) {
    for step in steps {
        match step {
            Step::Draw { strip, .. } => f(strip.texture),
            Step::Text { .. } => {}
            Step::Masked { mask, content } => {
                textures(mask, f);
                textures(content, f);
            }
        }
    }
}

/// Premultiplied color of each pixel in `rect`.
struct Canvas {
    rect: Rect,
    pixels: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(rect: Rect) -> Self {
        Self {
            rect,
            pixels: vec![[0.0; 4]; rect.width() * rect.height()],
        }
    }

    fn draw(&mut self, sc: &Sc, textures: &[Option<&Texture>], steps: &[Step]) {
        for step in steps {
            match step {
                Step::Draw {
                    strip,
                    matrix,
                    color,
                    blend,
                    stretch,
                } => {
                    let Some(texture) = textures.get(strip.texture).copied().flatten() else {
                        continue;
                    };
                    let points = sc
                        .points
                        .get(strip.start..strip.start + strip.len)
                        .unwrap_or(&[]);
                    let corners: Vec<Corner> = points
                        .iter()
                        .map(|p| {
                            let (x, y) = place(p, matrix, stretch);
                            Corner {
                                x: f64::from(x),
                                y: f64::from(y),
                                u: f64::from(p.u) / 65535.0 * texture.width as f64,
                                v: f64::from(p.v) / 65535.0 * texture.height as f64,
                            }
                        })
                        .collect();
                    for t in corners.windows(3) {
                        self.triangle(t, texture, color, *blend);
                    }
                }
                Step::Text { .. } => {}
                Step::Masked { mask, content } => {
                    let rect = self
                        .rect
                        .intersect(&bounds(sc, mask))
                        .intersect(&bounds(sc, content));
                    if rect.is_empty() {
                        continue;
                    }
                    let (mut m, mut c) = (Canvas::new(rect), Canvas::new(rect));
                    m.draw(sc, textures, mask);
                    c.draw(sc, textures, content);
                    for y in rect.y0..rect.y1 {
                        for x in rect.x0..rect.x1 {
                            let k = m.pixels[m.index(x, y)][3];
                            let src = c.pixels[c.index(x, y)].map(|v| v * k);
                            let i = self.index(x, y);
                            self.pixels[i] = mix(self.pixels[i], src, Blend::Normal);
                        }
                    }
                }
            }
        }
    }

    fn index(&self, x: i32, y: i32) -> usize {
        (y - self.rect.y0) as usize * self.rect.width() + (x - self.rect.x0) as usize
    }

    /// Fills the pixels whose centers are inside the triangle. Triangles that
    /// share an edge never fill the same pixel or leave a gap.
    fn triangle(&mut self, t: &[Corner], texture: &Texture, color: &Color, blend: Blend) {
        let (a, b, c) = (&t[0], &t[1], &t[2]);
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if area.abs() < 1e-9 {
            return;
        }
        // Texture position as a linear function of the pixel.
        let slope = |pa: f64, pb: f64, pc: f64| {
            let dx = ((pb - pa) * (c.y - a.y) - (pc - pa) * (b.y - a.y)) / area;
            let dy = ((pc - pa) * (b.x - a.x) - (pb - pa) * (c.x - a.x)) / area;
            (dx, dy, pa - dx * a.x - dy * a.y)
        };
        let (ux, uy, u0) = slope(a.u, b.u, c.u);
        let (vx, vy, v0) = slope(a.v, b.v, c.v);
        // Shrunken art averages several texture samples per pixel.
        let shrink = (ux * vy - uy * vx).abs().sqrt();
        let n = if shrink > 1.3 {
            (shrink.ceil() as usize).min(8)
        } else {
            1
        };

        let top = a.y.min(b.y).min(c.y);
        let bottom = a.y.max(b.y).max(c.y);
        let y0 = ((top - 0.5).ceil().max(f64::from(self.rect.y0))) as i32;
        let y1 = ((bottom - 0.5).ceil().min(f64::from(self.rect.y1))) as i32;
        for y in y0..y1 {
            let cy = f64::from(y) + 0.5;
            let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
            for (p, q) in [(a, b), (b, c), (c, a)] {
                // Always from the upper end, so both triangles on an edge get the same crossing.
                let (p, q) = if (p.y, p.x) <= (q.y, q.x) {
                    (p, q)
                } else {
                    (q, p)
                };
                if p.y <= cy && cy < q.y {
                    let x = p.x + (cy - p.y) * (q.x - p.x) / (q.y - p.y);
                    left = left.min(x);
                    right = right.max(x);
                }
            }
            if left >= right {
                continue;
            }
            let x0 = ((left - 0.5).ceil().max(f64::from(self.rect.x0))) as i32;
            let x1 = ((right - 0.5).ceil().min(f64::from(self.rect.x1))) as i32;
            for x in x0..x1 {
                let mut texel = [0.0f32; 4];
                for j in 0..n {
                    for i in 0..n {
                        let px = f64::from(x) + (i as f64 + 0.5) / n as f64;
                        let py = f64::from(y) + (j as f64 + 0.5) / n as f64;
                        let s = sample(texture, ux * px + uy * py + u0, vx * px + vy * py + v0);
                        for (t, s) in texel.iter_mut().zip(s) {
                            *t += s;
                        }
                    }
                }
                let k = 1.0 / (255 * n * n) as f32;
                let alpha = texel[3] * k * color.mul[3];
                let src = [0, 1, 2]
                    .map(|i| texel[i] * k * color.mul[i] * color.mul[3] + color.add[i] * alpha);
                let i = self.index(x, y);
                self.pixels[i] = mix(self.pixels[i], [src[0], src[1], src[2], alpha], blend);
            }
        }
    }
}

struct Corner {
    x: f64,
    y: f64,
    u: f64,
    v: f64,
}

/// Bilinear sample, 0 to 255 per channel.
fn sample(t: &Texture, u: f64, v: f64) -> [f32; 4] {
    let (u, v) = (u - 0.5, v - 0.5);
    let (fu, fv) = ((u - u.floor()) as f32, (v - v.floor()) as f32);
    let x = |d: i64| (u.floor() as i64 + d).clamp(0, t.width as i64 - 1) as usize;
    let y = |d: i64| (v.floor() as i64 + d).clamp(0, t.height as i64 - 1) as usize;
    let at = |x: usize, y: usize| t.pixels[y * t.width + x];
    let (x0, x1, y0, y1) = (x(0), x(1), y(0), y(1));
    let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
    std::array::from_fn(|i| {
        let top = f32::from(a[i]) * (1.0 - fu) + f32::from(b[i]) * fu;
        let bottom = f32::from(c[i]) * (1.0 - fu) + f32::from(d[i]) * fu;
        top * (1.0 - fv) + bottom * fv
    })
}

/// Blends premultiplied `s` over `d`. Added light doesn't cover what's behind
/// it, so it leaves the alpha alone and can make a color brighter than its alpha.
fn mix(d: [f32; 4], s: [f32; 4], blend: Blend) -> [f32; 4] {
    let alpha = s[3] + d[3] * (1.0 - s[3]);
    let color = |f: &dyn Fn(f32, f32) -> f32| {
        [
            f(d[0], s[0]).min(1.0),
            f(d[1], s[1]).min(1.0),
            f(d[2], s[2]).min(1.0),
        ]
    };
    let ([r, g, b], a) = match blend {
        Blend::Normal => (color(&|d, s0| s0 + d * (1.0 - s[3])), alpha),
        Blend::Multiply => (
            color(&|d0, s0| s0 * d0 + s0 * (1.0 - d[3]) + d0 * (1.0 - s[3])),
            alpha,
        ),
        Blend::Screen => (color(&|d, s0| s0 + d - s0 * d), d[3]),
        Blend::Add => (color(&|d, s0| d + s0), d[3]),
    };
    [r, g, b, a]
}

/// Straight alpha RGBA. Light added on empty ground gets just enough alpha to hold its color.
fn straight(p: [f32; 4]) -> [u8; 4] {
    let a = p[3].max(p[0]).max(p[1]).max(p[2]).min(1.0);
    let alpha = (a * 255.0).round() as u8;
    if alpha == 0 {
        return [0; 4];
    }
    let c = |v: f32| (v / a * 255.0).round().clamp(0.0, 255.0) as u8;
    [c(p[0]), c(p[1]), c(p[2]), alpha]
}

/// Draws the part of a frame inside `rect` as straight alpha RGBA. Works in
/// bands, so huge frames need little memory and use every core.
pub fn draw(sc: &Sc, textures: &[Option<&Texture>], steps: &[Step], rect: Rect) -> Vec<u8> {
    const BAND: usize = 256;
    let mut out = vec![0u8; rect.width() * rect.height() * 4];
    out.par_chunks_mut((rect.width() * BAND * 4).max(1))
        .enumerate()
        .for_each(|(i, chunk)| {
            let y0 = rect.y0 + (i * BAND) as i32;
            let mut canvas = Canvas::new(Rect {
                y0,
                y1: (y0 + BAND as i32).min(rect.y1),
                ..rect
            });
            canvas.draw(sc, textures, steps);
            for (o, p) in chunk.chunks_exact_mut(4).zip(&canvas.pixels) {
                o.copy_from_slice(&straight(*p));
            }
        });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn white() -> Texture {
        Texture {
            width: 1,
            height: 1,
            pixels: vec![[255; 4]],
        }
    }

    fn corner(x: f64, y: f64) -> Corner {
        Corner {
            x,
            y,
            u: 0.0,
            v: 0.0,
        }
    }

    #[test]
    fn shared_edges_fill_every_pixel_once() {
        let half = Color {
            mul: [1.0, 1.0, 1.0, 0.5],
            add: [0.0; 3],
        };
        let mut c = Canvas::new(Rect {
            x0: 0,
            y0: 0,
            x1: 20,
            y1: 20,
        });
        let quad = [
            corner(2.0, 3.0),
            corner(17.0, 3.0),
            corner(2.0, 15.0),
            corner(17.0, 15.0),
        ];
        for t in quad.windows(3) {
            c.triangle(t, &white(), &half, Blend::Normal);
        }
        for y in 0..20 {
            for x in 0..20 {
                let inside = (2..17).contains(&x) && (3..15).contains(&y);
                assert_eq!(
                    c.pixels[c.index(x, y)][3],
                    if inside { 0.5 } else { 0.0 },
                    "{x} {y}"
                );
            }
        }
    }

    #[test]
    fn stretching_keeps_the_corners() {
        let point = |x, y| Point { x, y, u: 0, v: 0 };
        let points = [point(-10.0, -10.0), point(10.0, 10.0)];
        let area = [-4.0, -4.0, 4.0, 4.0];
        // Three times as wide, half as high: 60 by 10 with corners 6 wide and 5 high.
        let s = Stretch::new(points.into_iter(), area, [3.0, 0.5]);
        let m = Matrix([3.0, 0.0, 0.0, 0.5, 0.0, 0.0]);
        let at = |x, y| {
            let (x, y) = s.apply(x, y);
            let (x, y) = m.apply(x, y);
            (x.round(), y.round())
        };
        assert_eq!(at(-10.0, -10.0), (-30.0, -5.0));
        assert_eq!(at(-4.0, -4.0), (-24.0, 0.0));
        assert_eq!(at(4.0, 4.0), (24.0, 0.0));
        assert_eq!(at(0.0, 10.0), (0.0, 5.0));
    }

    #[test]
    fn premultiplied_pixels_come_out_straight() {
        assert_eq!(straight([0.25, 0.0, 0.5, 0.5]), [128, 0, 255, 128]);
        assert_eq!(straight([0.0; 4]), [0; 4]);
    }

    #[test]
    fn added_light_keeps_its_color() {
        let p = mix([0.0; 4], [0.5, 0.25, 0.0, 0.0], Blend::Add);
        assert_eq!(straight(p), [255, 128, 0, 128]);
        let p = mix([0.5, 0.5, 0.5, 1.0], [0.25, 0.0, 0.0, 0.3], Blend::Add);
        assert_eq!(p, [0.75, 0.5, 0.5, 1.0]);
    }
}
