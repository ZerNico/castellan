//! One value per pixel, and the few filters we need on it.

/// A picture with one number per pixel.
#[derive(Clone)]
pub struct Plane {
    pub width: usize,
    pub height: usize,
    pub values: Vec<f32>,
}

impl Plane {
    pub fn new(width: usize, height: usize, values: Vec<f32>) -> Self {
        assert_eq!(values.len(), width * height);
        Self {
            width,
            height,
            values,
        }
    }

    pub fn at(&self, x: usize, y: usize) -> f32 {
        self.values[y * self.width + x]
    }

    /// Softened by a bell curve of width `sigma`, `reach` pixels to each side.
    /// Edges are mirrored.
    pub fn blur(&self, sigma: f32, reach: usize) -> Self {
        let r = reach as i64;
        let bell: Vec<f32> = (-r..=r)
            .map(|d| (-((d * d) as f32) / (2.0 * sigma * sigma)).exp())
            .collect();
        let sum: f32 = bell.iter().sum();
        let mirror = |i: i64, n: usize| {
            let last = n as i64 - 1;
            let i = i.abs();
            (if i > last { 2 * last - i } else { i }) as usize
        };
        let (w, h) = (self.width, self.height);
        let mut rows = vec![0.0; w * h];
        for y in 0..h {
            for x in 0..w {
                let v = bell.iter().zip(-r..);
                let v = v.map(|(k, d)| k * self.at(mirror(x as i64 + d, w), y));
                rows[y * w + x] = v.sum::<f32>() / sum;
            }
        }
        let mut out = vec![0.0; w * h];
        for (d, k) in (-r..).zip(&bell) {
            for y in 0..h {
                let from = mirror(y as i64 + d, h) * w;
                for x in 0..w {
                    out[y * w + x] += k * rows[from + x] / sum;
                }
            }
        }
        Self::new(w, h, out)
    }
}

/// The middle value, or between the two in the middle. `None` if there are none.
pub fn median(values: &mut [f32]) -> Option<f32> {
    values.sort_by(f32::total_cmp);
    let n = values.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(values[n / 2]),
        _ => Some(f32::midpoint(values[n / 2 - 1], values[n / 2])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_keeps_the_sum_and_spreads_evenly() {
        let mut values = vec![0.0; 81];
        values[40] = 9.0;
        let soft = Plane::new(9, 9, values).blur(1.0, 3);
        assert!((soft.values.iter().sum::<f32>() - 9.0).abs() < 1e-4);
        assert!((soft.at(3, 4) - soft.at(4, 5)).abs() < 1e-6);
        assert!(soft.at(4, 4) > soft.at(3, 4));
    }

    #[test]
    fn median_of_even_and_odd() {
        assert_eq!(median(&mut [3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(median(&mut [4.0, 1.0, 2.0, 3.0]), Some(2.5));
        assert_eq!(median(&mut []), None);
    }
}
