use crate::{Mesh, Point3, field::normalize};
use rokivisual_core::*;
use rokivisual_plot::{Key, Layer};

/// Specify either a number of interior thresholds or explicit increasing values.
#[derive(Clone, Debug)]
pub enum Levels {
    Count(usize),
    Values(Vec<f64>),
}
impl From<usize> for Levels {
    fn from(n: usize) -> Self {
        Self::Count(n)
    }
}
impl From<Vec<f64>> for Levels {
    fn from(v: Vec<f64>) -> Self {
        Self::Values(v)
    }
}
impl<const N: usize> From<[f64; N]> for Levels {
    fn from(v: [f64; N]) -> Self {
        Self::Values(v.into())
    }
}
impl Levels {
    pub fn resolve(&self, d: Domain) -> Result<Vec<f64>> {
        let levels = match self {
            Self::Count(n) => {
                if *n == 0 || *n > 4096 || d.span() == 0. {
                    return Err(Error::invalid(
                        "contours need 1..=4096 levels on a nonconstant field",
                    ));
                }
                (1..=*n)
                    .map(|i| d.lo + d.span() * (i as f64 / (*n + 1) as f64))
                    .collect()
            }
            Self::Values(v) => v.clone(),
        };
        if levels.is_empty()
            || levels.iter().any(|v| !v.is_finite())
            || levels.windows(2).any(|p| p[1] <= p[0])
        {
            return Err(Error::invalid(
                "levels must be finite and strictly increasing",
            ));
        }
        Ok(levels)
    }
}

fn intersect(a: Point3, b: Point3, z: f64) -> Point3 {
    let u = (z - a.2) / (b.2 - a.2);
    (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u, z)
}
fn clip(poly: &[Point3], z: f64, above: bool) -> Vec<Point3> {
    let Some(&last) = poly.last() else {
        return Vec::new();
    };
    let mut a = last;
    let mut out = Vec::with_capacity(poly.len() + 1);
    for &b in poly {
        let (pa, pb) = (a.2 >= z, b.2 >= z);
        if pa != pb {
            out.push(intersect(a, b, z));
        }
        if pb == above {
            out.push(b);
        }
        a = b;
    }
    out
}

#[derive(Clone, Debug)]
pub struct Isoline {
    pub level: f64,
    pub segments: Vec<[Point; 2]>,
}

impl Mesh {
    /// Piecewise-linear interpolation on each triangle, including irregular grids.
    pub fn isolines(&self, levels: impl Into<Levels>) -> Result<Vec<Isoline>> {
        let levels = levels.into().resolve(self.range()?)?;
        let mut lines: Vec<_> = levels
            .iter()
            .map(|&level| Isoline {
                level,
                segments: Vec::new(),
            })
            .collect();
        for tri in self.triangles() {
            let (lo, hi) = extrema(tri);
            let start = levels.partition_point(|&z| z <= lo);
            let end = levels.partition_point(|&z| z <= hi);
            for line in &mut lines[start..end] {
                let mut segment = [(0., 0.); 2];
                let mut n = 0;
                for i in 0..3 {
                    let (a, b) = (tri[i], tri[(i + 1) % 3]);
                    if (a.2 < line.level) != (b.2 < line.level) {
                        let p = intersect(a, b, line.level);
                        segment[n] = (p.0, p.1);
                        n += 1;
                    }
                }
                if n == 2 && segment[0] != segment[1] {
                    line.segments.push(segment);
                }
            }
        }
        Ok(lines)
    }

    pub fn contour(&self, levels: impl Into<Levels>, palette: Option<Palette>) -> Result<Layer> {
        let d = self.range()?;
        let lines = self.isolines(levels)?;
        Ok(Layer::new(self.bounds()?, move |area| {
            for line in &lines {
                if line.segments.is_empty() {
                    continue;
                }
                let mut paint = area.style.stroke();
                if let Some(pal) = &palette {
                    paint.stroke = pal.sample(normalize(d, line.level));
                }
                let parts = line
                    .segments
                    .iter()
                    .map(|p| vec![area.project(p[0]), area.project(p[1])])
                    .collect();
                area.canvas.path(parts, false, paint);
                area.canvas.tooltip(label(line.level, d.span()));
            }
            Ok(())
        }))
    }

    /// Intersect triangles with the two half-spaces bounding each color band.
    /// No rasterization is involved, including for nonuniform grids.
    pub fn contourf(&self, levels: impl Into<Levels>, palette: Palette) -> Result<Layer> {
        let d = self.range()?;
        let levels = levels.into().resolve(d)?;
        let mut bands = vec![Vec::<Vec<Point>>::new(); levels.len() + 1];
        for tri in self.triangles() {
            let (lo, hi) = extrema(tri);
            let start = levels.partition_point(|&z| z <= lo);
            let end = levels.partition_point(|&z| z <= hi);
            for i in start..=end {
                let mut poly = if i == 0 {
                    tri.to_vec()
                } else {
                    clip(&tri, levels[i - 1], true)
                };
                if i < levels.len() {
                    poly = clip(&poly, levels[i], false);
                }
                if poly.len() >= 3 {
                    bands[i].push(poly.into_iter().map(|(x, y, _)| (x, y)).collect());
                }
            }
        }
        Ok(Layer::new(self.bounds()?, move |area| {
            for (i, band) in bands.iter().enumerate() {
                if band.is_empty() {
                    continue;
                }
                let low = if i == 0 {
                    d.lo
                } else {
                    levels[i - 1].max(d.lo)
                };
                let high = if i == levels.len() {
                    d.hi
                } else {
                    levels[i].min(d.hi)
                };
                let color = palette.sample(normalize(d, 0.5 * low + 0.5 * high));
                let parts = band
                    .iter()
                    .map(|p| p.iter().map(|&v| area.project(v)).collect())
                    .collect();
                area.canvas.path(
                    parts,
                    true,
                    Paint::fill(color)
                        .edge(color, 0.4)
                        .opacity(area.style.opacity),
                );
                area.canvas.tooltip(format!(
                    "{} … {}",
                    label(low, d.span()),
                    label(high, d.span())
                ));
            }
            Ok(())
        })
        .key(Key::Patch)
        .z_index(-2))
    }
}
fn extrema(tri: [Point3; 3]) -> (f64, f64) {
    (
        tri[0].2.min(tri[1].2).min(tri[2].2),
        tri[0].2.max(tri[1].2).max(tri[2].2),
    )
}
