use crate::distribution::{Summary, percentile, sorted};
use kernix::{Kahen, Order, Tensor};
use rokivisual_core::*;

/// Reproducible, non-cryptographic sampling for bootstrap and jitter.
pub(crate) struct Sampler(pub u64);
impl Sampler {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut v = self.0;
        v = (v ^ (v >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        v = (v ^ (v >> 27)).wrapping_mul(0x94d049bb133111eb);
        v ^ (v >> 31)
    }
    pub fn fraction(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn index(&mut self, n: usize) -> usize {
        ((self.next() as u128 * n as u128) >> 64) as usize
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Bootstrap {
    pub level: f64,
    pub samples: usize,
    pub seed: u64,
}
impl Default for Bootstrap {
    fn default() -> Self {
        Self {
            level: 0.95,
            samples: 500,
            seed: 42,
        }
    }
}
impl Bootstrap {
    fn validate(self) -> Result<()> {
        if self.level <= 0.
            || self.level >= 1.
            || !self.level.is_finite()
            || !(2..=1_000_000).contains(&self.samples)
        {
            return Err(Error::invalid(
                "bootstrap requires 0 < level < 1 and 2..=1000000 samples",
            ));
        }
        Ok(())
    }
    fn interval(self, values: &mut [f64]) -> (f64, f64) {
        values.sort_by(f64::total_cmp);
        let tail = (1. - self.level) * 0.5;
        (percentile(values, tail), percentile(values, 1. - tail))
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub enum Estimator {
    #[default]
    Mean,
    Median,
    Sum,
    Min,
    Max,
    Count,
    Quantile(f64),
}

impl Estimator {
    pub fn compute(self, data: &[f64]) -> Result<f64> {
        let v = sorted(data)?;
        Ok(match self {
            Self::Mean => Summary::from_sorted(&v).mean,
            Self::Median => percentile(&v, 0.5),
            Self::Sum => v.iter().sum(),
            Self::Min => v[0],
            Self::Max => v[v.len() - 1],
            Self::Count => v.len() as f64,
            Self::Quantile(p) if (0.0..=1.).contains(&p) => percentile(&v, p),
            _ => return Err(Error::invalid("quantile must be in [0,1]")),
        })
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub enum Interval {
    None,
    StdDev,
    #[default]
    StdError,
    Percentile(f64),
    Bootstrap(Bootstrap),
}

#[derive(Clone, Copy, Debug)]
pub struct Estimate {
    pub value: f64,
    pub low: f64,
    pub high: f64,
    pub count: usize,
}

/// Estimate a sample statistic and the requested interval. Standard error
/// here is the standard error of the arithmetic mean.
pub fn estimate(data: &[f64], estimator: Estimator, interval: Interval) -> Result<Estimate> {
    let v = sorted(data)?;
    let n = v.len();
    let value = estimator.compute(&v)?;
    let (low, high) = match interval {
        Interval::None => (value, value),
        Interval::StdDev | Interval::StdError => {
            let mut width = Summary::from_sorted(&v).std_dev;
            if matches!(interval, Interval::StdError) {
                if !matches!(estimator, Estimator::Mean) {
                    return Err(Error::invalid("standard error requires the mean estimator"));
                }
                width /= (n as f64).sqrt();
            }
            (value - width, value + width)
        }
        Interval::Percentile(mass) => {
            if !(0.0..=1.).contains(&mass) {
                return Err(Error::invalid("invalid percentile interval"));
            }
            let tail = (1. - mass) * 0.5;
            (percentile(&v, tail), percentile(&v, 1. - tail))
        }
        Interval::Bootstrap(config) => {
            config.validate()?;
            let mut rng = Sampler(config.seed);
            let mut estimates = Vec::with_capacity(config.samples);
            let mut sample = vec![0.; n];
            for _ in 0..config.samples {
                for x in &mut sample {
                    *x = v[rng.index(n)];
                }
                estimates.push(estimator.compute(&sample)?);
            }
            config.interval(&mut estimates)
        }
    };
    Ok(Estimate {
        value,
        low,
        high,
        count: n,
    })
}

/// Coefficients in ascending powers of z = (x - center) / scale.
/// Centering keeps the QR system well scaled for large timestamps.
#[derive(Clone, Debug)]
pub struct Polynomial {
    pub coefficients: Vec<f64>,
    pub center: f64,
    pub scale: f64,
    pub r_squared: Option<f64>,
}
impl Polynomial {
    pub fn predict(&self, x: f64) -> f64 {
        let z = (x - self.center) / self.scale;
        self.coefficients
            .iter()
            .rev()
            .fold(0., |acc, c| acc * z + c)
    }
    pub fn slope(&self) -> Option<f64> {
        (self.coefficients.len() == 2).then(|| self.coefficients[1] / self.scale)
    }
    pub fn intercept(&self) -> f64 {
        self.predict(0.)
    }
}

pub fn finite_pairs(points: &[Point]) -> Result<Vec<Point>> {
    let v: Vec<_> = points
        .iter()
        .copied()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    if v.is_empty() {
        return Err(Error::Empty);
    }
    Ok(v)
}

fn linear_moments(points: impl Iterator<Item = Point>) -> Option<(f64, f64, f64, f64, f64)> {
    let (mut mx, mut my, mut sx, mut sy, mut xy) = (0., 0., 0., 0., 0.);
    for (i, (x, y)) in points.enumerate() {
        let n = (i + 1) as f64;
        let (dx, dy) = (x - mx, y - my);
        mx += dx / n;
        my += dy / n;
        sx += dx * (x - mx);
        sy += dy * (y - my);
        xy += dx * (y - my);
    }
    (sx > 0. && sx.is_finite() && sy.is_finite() && xy.is_finite()).then_some((mx, my, sx, sy, xy))
}

/// Pairwise-complete Pearson correlation. Constant axes have no correlation.
pub fn pearson(points: &[Point]) -> Result<f64> {
    let (_, _, sx, sy, xy) =
        linear_moments(finite_pairs(points)?.into_iter()).ok_or(Error::InvalidRange)?;
    if sy <= 0. {
        return Err(Error::InvalidRange);
    }
    Ok((xy / sx.sqrt() / sy.sqrt()).clamp(-1., 1.))
}
pub fn polyfit(points: &[Point], degree: usize) -> Result<Polynomial> {
    let v = finite_pairs(points)?;
    let n = v.len();
    if degree >= n || degree > 32 {
        return Err(Error::invalid(
            "degree must be <= 32 and smaller than the sample size",
        ));
    }
    let mut x = Domain::empty();
    let mut mean = 0.;
    let mut ss = 0.;
    for (i, &(t, y)) in v.iter().enumerate() {
        x.include(t);
        let dy = y - mean;
        mean += dy / (i + 1) as f64;
        ss += dy * (y - mean);
    }
    let center = x.lo + x.span() * 0.5;
    let scale = if degree == 0 { 1. } else { x.span() * 0.5 };
    if scale == 0. || !scale.is_finite() {
        return Err(Error::invalid("regression needs distinct x coordinates"));
    }
    let mut design = Vec::with_capacity(n * (degree + 1));
    for &(t, _) in &v {
        let mut term = 1.;
        for _ in 0..=degree {
            design.push(term);
            term *= (t - center) / scale;
        }
    }
    let tensor = |vals: Vec<f64>, dims: &[usize]| -> Result<Tensor<f64>> {
        let shape = Kahen::new(dims).map_err(|e| Error::invalid(e.to_string()))?;
        Tensor::from_vec(vals, shape, Order::C).map_err(Error::Tensor)
    };
    let a = tensor(design, &[n, degree + 1])?;
    let b = tensor(v.iter().map(|p| p.1).collect(), &[n])?;
    let coef = kernix::least_squares(&a, &b)
        .map_err(|e| Error::invalid(format!("polynomial fit: {e}")))?;
    let mut fit = Polynomial {
        coefficients: coef.storage_slice().to_vec(),
        center,
        scale,
        r_squared: None,
    };
    if ss > 0. {
        let rss = v
            .iter()
            .map(|&(x, y)| (y - fit.predict(x)).powi(2))
            .sum::<f64>();
        fit.r_squared = Some(1. - rss / ss);
    }
    Ok(fit)
}

/// Pointwise percentile band for a linear fit, resampling whole pairs.
/// Resamples with no x variation are omitted.
pub fn regression_band(
    points: &[Point],
    xs: &[f64],
    config: Bootstrap,
) -> Result<Vec<(f64, f64, f64)>> {
    config.validate()?;
    let v = finite_pairs(points)?;
    let mut rng = Sampler(config.seed);
    let mut fits = Vec::new();
    for _ in 0..config.samples {
        if let Some((mx, my, sx, _, xy)) =
            linear_moments((0..v.len()).map(|_| v[rng.index(v.len())]))
        {
            fits.push((mx, my, xy / sx));
        }
    }
    if fits.len() < 2 {
        return Err(Error::invalid("insufficient variation for regression band"));
    }
    Ok(xs
        .iter()
        .map(|&x| {
            let mut y: Vec<_> = fits.iter().map(|&(mx, my, m)| my + m * (x - mx)).collect();
            let (a, b) = config.interval(&mut y);
            (x, a, b)
        })
        .collect())
}
