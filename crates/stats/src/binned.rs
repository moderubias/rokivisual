use crate::finite_pairs;
use rokivisual_core::*;
use rokivisual_plot::{Bounds, Key, Layer};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinShape {
    Rect,
    Hex,
}
#[derive(Clone, Debug)]
pub struct Bin2D {
    pub center: Point,
    pub count: usize,
    pub polygon: Vec<Point>,
}
#[derive(Clone, Debug)]
pub struct Binned {
    pub bounds: Bounds,
    pub cells: Vec<Bin2D>,
}
impl Binned {
    /// Count observations on a regular grid in normalized data coordinates.
    /// Empty cells are transparent and are not materialized.
    pub fn compute(points: &[Point], nx: usize, ny: usize, shape: BinShape) -> Result<Self> {
        if nx == 0 || ny == 0 || nx > 1_000_000 || ny > 1_000_000 {
            return Err(Error::invalid("invalid 2D bin counts"));
        }
        let v = finite_pairs(points)?;
        let mut b = Bounds::points(&v)?;
        for d in [&mut b.x, &mut b.y] {
            if d.hi == d.lo {
                d.lo -= 0.5;
                d.hi += 0.5;
            }
            if !d.span().is_finite() || d.span() == 0. {
                return Err(Error::InvalidRange);
            }
        }
        let (w, h) = (b.x.span() / nx as f64, b.y.span() / ny as f64);
        if w == 0. || h == 0. {
            return Err(Error::InvalidRange);
        }
        let mut counts = BTreeMap::new();
        let offset = |row: i64| 0.5 * (row.rem_euclid(2) as f64);
        for (x, y) in v {
            let (x, y) = ((x - b.x.lo) / w, (y - b.y.lo) / h);
            let bin = match shape {
                BinShape::Rect => (
                    (x.floor() as i64).min(nx as i64 - 1),
                    (y.floor() as i64).min(ny as i64 - 1),
                ),
                BinShape::Hex => {
                    // Nearest center on a staggered triangular lattice.
                    let mut best = (0, 0);
                    let mut distance = f64::INFINITY;
                    for row in [y.floor() as i64, y.ceil() as i64] {
                        let col = (x - offset(row)).round() as i64;
                        let d = (x - col as f64 - offset(row)).powi(2)
                            + 0.75 * (y - row as f64).powi(2);
                        if d < distance {
                            distance = d;
                            best = (col, row);
                        }
                    }
                    best
                }
            };
            *counts.entry(bin).or_insert(0) += 1;
        }
        let mut bounds = b;
        let mut cells = Vec::with_capacity(counts.len());
        for ((i, j), count) in counts {
            let (x, y) = (b.x.lo + i as f64 * w, b.y.lo + j as f64 * h);
            let (center, polygon) = match shape {
                BinShape::Rect => (
                    (x + w / 2., y + h / 2.),
                    vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)],
                ),
                BinShape::Hex => {
                    let x = x + offset(j) * w;
                    (
                        (x, y),
                        vec![
                            (x - w / 2., y - h / 3.),
                            (x, y - h * 2. / 3.),
                            (x + w / 2., y - h / 3.),
                            (x + w / 2., y + h / 3.),
                            (x, y + h * 2. / 3.),
                            (x - w / 2., y + h / 3.),
                        ],
                    )
                }
            };
            for &p in &polygon {
                bounds.include(p);
            }
            cells.push(Bin2D {
                center,
                count,
                polygon,
            });
        }
        Ok(Self { bounds, cells })
    }
    pub fn max_count(&self) -> usize {
        self.cells.iter().map(|b| b.count).max().unwrap_or(0)
    }
    pub fn layer(self, palette: Palette) -> Layer {
        let max = self.max_count() as f64;
        Layer::new(self.bounds, move |area| {
            for cell in &self.cells {
                let fill = palette.sample(cell.count as f64 / max);
                area.polygon(
                    cell.polygon.iter().copied(),
                    Paint::fill(fill).opacity(area.style.opacity),
                );
                area.canvas.tooltip(format!("n = {}", cell.count));
            }
            Ok(())
        })
        .key(Key::Patch)
    }
}
