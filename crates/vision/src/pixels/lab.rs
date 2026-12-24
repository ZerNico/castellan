//! Colors by lightness, green to red, and blue to yellow, where equal
//! distances look equally different.

use coc_game::Frame;

use crate::pixels::plane::Plane;

/// The frame's colors, softened a little. Each value goes from 0 to 255 with
/// 128 as neutral, like OpenCV's.
pub fn lab(frame: &Frame) -> Vec<[f32; 3]> {
    let soft = [0, 1, 2].map(|c| {
        let values = frame.pixels.iter().skip(c).step_by(3);
        let values = values.map(|v| f32::from(*v)).collect();
        Plane::new(frame.width, frame.height, values).blur(1.0, 3)
    });
    let light: Vec<f32> = (0..=255u8)
        .map(|v| {
            let v = f32::from(v) / 255.0;
            if v > 0.040_45 {
                ((v + 0.055) / 1.055).powf(2.4)
            } else {
                v / 12.92
            }
        })
        .collect();
    let curve = |v: f32| {
        if v > 0.008_856 {
            v.cbrt()
        } else {
            7.787 * v + 16.0 / 116.0
        }
    };
    (0..frame.width * frame.height)
        .map(|i| {
            let [r, g, b] = [0, 1, 2].map(|c| light[soft[c].values[i].round() as usize]);
            let x = curve((0.412_453 * r + 0.357_58 * g + 0.180_423 * b) / 0.950_456);
            let y = curve(0.212_671 * r + 0.715_16 * g + 0.072_169 * b);
            let z = curve((0.019_334 * r + 0.119_193 * g + 0.950_227 * b) / 1.088_754);
            let l = (116.0 * y - 16.0) * 255.0 / 100.0;
            [l, 500.0 * (x - y) + 128.0, 200.0 * (y - z) + 128.0].map(f32::round)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_colors() {
        let one = |c: [u8; 3]| lab(&Frame::new(5, 5, c.repeat(25)))[12];
        assert_eq!(one([255, 255, 255]), [255.0, 128.0, 128.0]);
        assert_eq!(one([0, 0, 0]), [0.0, 128.0, 128.0]);
        assert_eq!(one([255, 0, 0]), [136.0, 208.0, 195.0]);
    }
}
