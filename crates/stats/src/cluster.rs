use rokivisual_core::*;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Linkage {
    Single,
    Complete,
    #[default]
    Average,
}
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Distance {
    #[default]
    Euclidean,
    Manhattan,
    Correlation,
}

#[derive(Clone, Copy, Debug)]
pub struct Merge {
    pub left: usize,
    pub right: usize,
    pub distance: f64,
    pub count: usize,
}

/// Leaves have ids 0..n. Each subsequent merge has id n + its index.
/// The order of independent merges is unspecified. Parents always follow children.
#[derive(Clone, Debug)]
pub struct Dendrogram {
    order: Vec<usize>,
    merges: Vec<Merge>,
}

impl Dendrogram {
    /// Nearest-neighbor chain agglomeration with a compact symmetric distance matrix.
    pub fn fit(rows: &[Vec<f64>], metric: Distance, linkage: Linkage) -> Result<Self> {
        let n = rows.len();
        if n == 0 || rows[0].is_empty() {
            return Err(Error::Empty);
        }
        let len = rows[0].len();
        for row in rows {
            check_len(len, row.len(), "features")?;
            if !row.iter().all(|v| v.is_finite()) {
                return Err(Error::invalid(
                    "clustering requires complete finite observations",
                ));
            }
        }
        let size = n.checked_mul(n - 1).ok_or(Error::InvalidRange)? / 2;
        let mut matrix = Vec::new();
        matrix
            .try_reserve_exact(size)
            .map_err(|_| Error::invalid("distance matrix is too large"))?;
        for (i, x) in rows.iter().enumerate() {
            for y in &rows[..i] {
                let pairs = || x.iter().copied().zip(y.iter().copied());
                let d = match metric {
                    Distance::Euclidean => pairs().fold(0.0_f64, |norm, (u, v)| norm.hypot(u - v)),
                    Distance::Manhattan => pairs().map(|(u, v)| (u - v).abs()).sum(),
                    Distance::Correlation => 1. - crate::pearson(&pairs().collect::<Vec<_>>())?,
                };
                if !d.is_finite() {
                    return Err(Error::InvalidRange);
                }
                matrix.push(d);
            }
        }
        let index = |i: usize, j: usize| {
            let a = i.max(j);
            a * (a - 1) / 2 + i.min(j)
        };
        let mut active: Vec<_> = (0..n).collect();
        let mut ids = active.clone();
        let mut counts = vec![1usize; n];
        let mut chain: Vec<usize> = Vec::new();
        let mut merges = Vec::with_capacity(n - 1);
        while active.len() > 1 {
            if chain.is_empty() {
                chain.push(active[0]);
            }
            let i = chain[chain.len() - 1];
            let prev = chain.iter().rev().nth(1).copied();
            let mut j = prev.unwrap_or_else(|| if i == active[0] { active[1] } else { active[0] });
            for &k in &active {
                if i != k && matrix[index(i, k)] < matrix[index(i, j)] {
                    j = k;
                }
            }
            if prev != Some(j) {
                chain.push(j);
                continue;
            }
            chain.truncate(chain.len() - 2);
            let count = counts[i] + counts[j];
            merges.push(Merge {
                left: ids[j],
                right: ids[i],
                distance: matrix[index(i, j)],
                count,
            });
            for &k in &active {
                if k == i || k == j {
                    continue;
                }
                let (a, b) = (matrix[index(i, k)], matrix[index(j, k)]);
                matrix[index(j, k)] = match linkage {
                    Linkage::Single => a.min(b),
                    Linkage::Complete => a.max(b),
                    Linkage::Average => b + (a - b) * (counts[i] as f64 / count as f64),
                };
            }
            counts[j] = count;
            ids[j] = n + merges.len() - 1;
            active.retain(|&slot| slot != i);
        }
        let mut stack = vec![ids[active[0]]];
        let mut order = Vec::with_capacity(n);
        while let Some(i) = stack.pop() {
            if i < n {
                order.push(i);
            } else {
                let merge = merges[i - n];
                stack.push(merge.right);
                stack.push(merge.left);
            }
        }
        Ok(Self { order, merges })
    }
    pub fn order(&self) -> &[usize] {
        &self.order
    }
    pub fn merges(&self) -> &[Merge] {
        &self.merges
    }

    /// Draw branches against the top or left side of a heatmap.
    pub fn draw(&self, c: &mut Canvas, box_: Rect, top: bool, color: Color) {
        let size = self.order.len();
        let max = self.merges.last().map_or(0., |m| m.distance);
        let mut coords = vec![(0., 0.); size];
        for (i, &leaf) in self.order.iter().enumerate() {
            coords[leaf] = ((i as f64 + 0.5) / size as f64, 0.);
        }
        let point = |u: f64, v: f64| {
            if top {
                (box_.x + u * box_.w, box_.bottom() - v * box_.h)
            } else {
                (box_.right() - v * box_.w, box_.y + u * box_.h)
            }
        };
        for m in &self.merges {
            let (a, x) = coords[m.left];
            let (b, y) = coords[m.right];
            let d = if max == 0. { 0. } else { m.distance / max };
            c.polyline(
                vec![point(a, x), point(a, d), point(b, d), point(b, y)],
                Paint::stroke(color, 1.3),
            );
            c.tooltip(format!("n = {}, d = {}", m.count, label(m.distance, 1.)));
            coords.push(((a + b) * 0.5, d));
        }
    }
}
