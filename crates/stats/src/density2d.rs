use crate::{Summary, finite_pairs};
use kernix::{Kahen, Order, Tensor};
use rokivisual_core::*;

/// A product Gaussian kernel with independent x and y bandwidths.
#[derive(Clone, Copy, Debug)]
pub struct Kde2d {
    pub shape: (usize, usize),
    pub bandwidth: Option<(f64, f64)>,
    pub cut: f64,
}
impl Default for Kde2d {
    fn default() -> Self {
        Self {
            shape: (72, 72),
            bandwidth: None,
            cut: 3.,
        }
    }
}
#[derive(Clone, Debug)]
pub struct DensityGrid {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub density: Vec<f64>,
}
impl Kde2d {
    pub fn shape(mut self, nx: usize, ny: usize) -> Self {
        self.shape = (nx, ny);
        self
    }
    pub fn bandwidth(mut self, x: f64, y: f64) -> Self {
        self.bandwidth = Some((x, y));
        self
    }
    pub fn cut(mut self, n: f64) -> Self {
        self.cut = n;
        self
    }

    /// Default widths are per-axis sample deviations multiplied by n^(-1/6).
    /// The product is accumulated in chunks to bound working memory.
    pub fn compute(self, points: &[Point]) -> Result<DensityGrid> {
        let points = finite_pairs(points)?;
        let (nx, ny) = self.shape;
        if !(2..=4096).contains(&nx)
            || !(2..=4096).contains(&ny)
            || !self.cut.is_finite()
            || self.cut < 0.
        {
            return Err(Error::invalid(
                "density grid needs 2..=4096 samples per axis and finite nonnegative cut",
            ));
        }
        let sx = Summary::from_data(&points.iter().map(|p| p.0).collect::<Vec<_>>())?;
        let sy = Summary::from_data(&points.iter().map(|p| p.1).collect::<Vec<_>>())?;
        let k = (points.len() as f64).powf(-1. / 6.);
        let (hx, hy) = self.bandwidth.unwrap_or((k * sx.std_dev, k * sy.std_dev));
        if !hx.is_finite() || !hy.is_finite() || hx <= 0. || hy <= 0. {
            return Err(Error::invalid("both kernel bandwidths must be positive"));
        }
        let axis = |s: Summary, h: f64, n: usize| -> Result<Vec<f64>> {
            let lo = s.min - self.cut * h;
            let hi = s.max + self.cut * h;
            if lo >= hi || !(hi - lo).is_finite() {
                return Err(Error::InvalidRange);
            }
            Ok((0..n)
                .map(|i| lo + (hi - lo) * (i as f64 / (n - 1) as f64))
                .collect())
        };
        let x = axis(sx, hx, nx)?;
        let y = axis(sy, hy, ny)?;
        let mut density = vec![0.0; nx * ny];
        let norm = std::f64::consts::TAU * hx * hy * points.len() as f64;
        if !norm.is_finite() || norm == 0. {
            return Err(Error::InvalidRange);
        }
        let matrix = |vals: Vec<f64>, shape: [usize; 2]| -> Result<Tensor<f64>> {
            let shape = Kahen::new(shape).map_err(|e| Error::invalid(e.to_string()))?;
            Tensor::from_vec(vals, shape, Order::C).map_err(Error::Tensor)
        };
        for part in points.chunks(512) {
            let xs = part
                .iter()
                .flat_map(|&(u, _)| x.iter().map(move |x| (-0.5 * ((x - u) / hx).powi(2)).exp()));
            let ys = y.iter().flat_map(|&y| {
                part.iter()
                    .map(move |&(_, v)| (-0.5 * ((y - v) / hy).powi(2)).exp())
            });
            let x_kernels = matrix(xs.collect(), [part.len(), nx])?;
            let y_kernels = matrix(ys.collect(), [ny, part.len()])?;
            let product = kernix::matmul(&y_kernels, &x_kernels)
                .map_err(|e| Error::invalid(e.to_string()))?;
            for (dst, val) in density.iter_mut().zip(product.storage_slice()) {
                *dst += val / norm;
            }
        }
        Ok(DensityGrid { x, y, density })
    }
}
impl DensityGrid {
    /// Density thresholds enclosing the requested approximate probability
    /// masses on the sampled grid. Returned in ascending order for contours.
    pub fn thresholds(&self, masses: &[f64]) -> Result<Vec<f64>> {
        let mut d = self.density.clone();
        let sum: f64 = d.iter().sum();
        if !sum.is_finite() || sum <= 0. || masses.is_empty() {
            return Err(Error::InvalidRange);
        }
        d.sort_by(|a, b| b.total_cmp(a));
        let mut thresholds = Vec::new();
        for &mass in masses {
            if !(mass > 0. && mass < 1.) {
                return Err(Error::invalid(
                    "enclosed probability must be between 0 and 1",
                ));
            }
            let mut cumul = 0.;
            for &v in &d {
                cumul += v;
                if cumul >= mass * sum {
                    thresholds.push(v);
                    break;
                }
            }
        }
        thresholds.sort_by(f64::total_cmp);
        thresholds.dedup();
        Ok(thresholds)
    }
}
