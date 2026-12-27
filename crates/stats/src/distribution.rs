use rokivisual_core::*;
use rokivisual_plot::{self as marks, Bar, Bounds, Layer, Step};

pub(crate) fn sorted(data: &[f64]) -> Result<Vec<f64>> {
    let mut v: Vec<_> = data.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return Err(Error::Empty);
    }
    v.sort_by(f64::total_cmp);
    Ok(v)
}
pub(crate) fn percentile(v: &[f64], p: f64) -> f64 {
    let pos = p * (v.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    v[lo] * (1. - pos.fract()) + v[hi] * pos.fract()
}

/// Linear interpolation between adjacent order statistics at (n − 1) p.
pub fn quantile(data: &[f64], p: f64) -> Result<f64> {
    if !(0.0..=1.0).contains(&p) {
        return Err(Error::invalid("quantile must be in [0,1]"));
    }
    Ok(percentile(&sorted(data)?, p))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub count: usize,
    pub min: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub max: f64,
    pub mean: f64,
    pub std_dev: f64,
}
impl Summary {
    pub fn from_data(data: &[f64]) -> Result<Self> {
        Ok(Self::from_sorted(&sorted(data)?))
    }
    pub(crate) fn from_sorted(v: &[f64]) -> Self {
        let n = v.len();
        let (mut mean, mut m2) = (0., 0.);
        for (i, &x) in v.iter().enumerate() {
            let d = x - mean;
            mean += d / (i + 1) as f64;
            m2 += d * (x - mean);
        }
        Self {
            count: n,
            min: v[0],
            q1: percentile(v, 0.25),
            median: percentile(v, 0.5),
            q3: percentile(v, 0.75),
            max: v[n - 1],
            mean,
            std_dev: if n == 1 {
                0.
            } else {
                (m2 / (n - 1) as f64).sqrt()
            },
        }
    }
    pub fn iqr(self) -> f64 {
        self.q3 - self.q1
    }
}

/// Use a fixed bin count, explicit edges, or a data-driven width.
#[derive(Clone, Debug, Default)]
pub enum Bins {
    #[default]
    Auto,
    Count(usize),
    Edges(Vec<f64>),
}
impl From<usize> for Bins {
    fn from(n: usize) -> Self {
        Self::Count(n)
    }
}
impl From<Vec<f64>> for Bins {
    fn from(edges: Vec<f64>) -> Self {
        Self::Edges(edges)
    }
}
impl<const N: usize> From<[f64; N]> for Bins {
    fn from(edges: [f64; N]) -> Self {
        Self::Edges(edges.into())
    }
}
impl Bins {
    pub fn edges(&self, data: &[f64]) -> Result<Vec<f64>> {
        let mut d = Domain::empty();
        for &v in data {
            d.include(v);
        }
        if d.is_empty() {
            return Err(Error::Empty);
        }
        let count = match self {
            Self::Count(n) => *n,
            Self::Edges(e) => {
                if e.len() < 2
                    || !e.iter().all(|x| x.is_finite())
                    || !e
                        .windows(2)
                        .all(|p| p[1] > p[0] && (p[1] - p[0]).is_finite())
                {
                    return Err(Error::invalid(
                        "histogram edges must be finite and strictly increasing",
                    ));
                }
                return Ok(e.clone());
            }
            Self::Auto => {
                let s = Summary::from_data(data)?;
                let width = 2. * s.iqr() / (s.count as f64).cbrt();
                if width > 0. {
                    (d.span() / width).ceil().clamp(1., 4096.) as usize
                } else {
                    (s.count as f64).log2().ceil() as usize + 1
                }
            }
        };
        if !(1..=1_000_000).contains(&count) {
            return Err(Error::invalid("expected 1 to 1000000 histogram bins"));
        }
        if d.lo == d.hi {
            let pad = (d.lo.abs() * 0.05).max(0.5);
            d.lo -= pad;
            d.hi += pad;
        }
        if !d.span().is_finite() {
            return Err(Error::InvalidRange);
        }
        let mut edges: Vec<_> = (0..count)
            .map(|i| d.lo + d.span() * (i as f64 / count as f64))
            .collect();
        edges.push(d.hi);
        if edges.windows(2).any(|p| p[0] >= p[1]) {
            return Err(Error::InvalidRange);
        }
        Ok(edges)
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Stat {
    #[default]
    Count,
    Frequency,
    Probability,
    Percent,
    Density,
}
#[derive(Clone, Debug, Default)]
pub struct Hist {
    pub bins: Bins,
    pub stat: Stat,
    pub cumulative: bool,
    pub weights: Option<Vec<f64>>,
}

#[derive(Clone, Debug)]
pub struct Histogram {
    pub edges: Vec<f64>,
    pub heights: Vec<f64>,
}
impl Hist {
    pub fn new(bins: impl Into<Bins>) -> Self {
        Self {
            bins: bins.into(),
            ..Default::default()
        }
    }
    pub fn stat(mut self, stat: Stat) -> Self {
        self.stat = stat;
        self
    }
    pub fn cumulative(mut self, on: bool) -> Self {
        self.cumulative = on;
        self
    }
    pub fn weights(mut self, w: impl IntoIterator<Item: Number>) -> Self {
        self.weights = Some(w.into_iter().map(Number::to_f64).collect());
        self
    }
    /// Bins are left-inclusive, with the rightmost edge included in the final bin.
    /// The denominator is the total weight inside the selected range.
    pub fn compute(&self, data: &[f64]) -> Result<Histogram> {
        let edges = self.bins.edges(data)?;
        let n = edges.len() - 1;
        if let Some(w) = &self.weights {
            check_len(data.len(), w.len(), "weights")?;
            if w.iter().any(|&v| !v.is_finite() || v < 0.) {
                return Err(Error::invalid("weights must be finite and nonnegative"));
            }
        }
        let mut heights = vec![0.; n];
        for (i, &v) in data.iter().enumerate() {
            if !v.is_finite() || v < edges[0] || v > edges[n] {
                continue;
            }
            let bin = (edges.partition_point(|x| *x <= v) - 1).min(n - 1);
            heights[bin] += self.weights.as_ref().map_or(1., |w| w[i]);
        }
        let sum: f64 = heights.iter().sum();
        if sum == 0. {
            return Err(Error::Empty);
        }
        if !sum.is_finite() {
            return Err(Error::InvalidRange);
        }
        let mut cum = 0.;
        for (i, h) in heights.iter_mut().enumerate() {
            let dx = edges[i + 1] - edges[i];
            let f = match self.stat {
                Stat::Count | Stat::Frequency => *h,
                Stat::Probability | Stat::Density => *h / sum,
                Stat::Percent => 100. * (*h / sum),
            };
            cum += f;
            *h = if self.cumulative {
                cum
            } else if matches!(self.stat, Stat::Density | Stat::Frequency) {
                f / dx
            } else {
                f
            };
        }
        Ok(Histogram { edges, heights })
    }
}
impl Histogram {
    pub fn layer(&self, horizontal: bool) -> Result<Layer> {
        check_len(self.heights.len() + 1, self.edges.len(), "edges")?;
        marks::bars(
            self.edges
                .windows(2)
                .zip(&self.heights)
                .map(|(e, &h)| Bar::new(e[0], e[1], 0., h))
                .collect(),
            horizontal,
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Kde {
    pub bandwidth: Option<f64>,
    pub adjust: f64,
    pub points: usize,
    pub cut: f64,
    pub clip: Option<(f64, f64)>,
}
impl Default for Kde {
    fn default() -> Self {
        Self {
            bandwidth: None,
            adjust: 1.,
            points: 256,
            cut: 3.,
            clip: None,
        }
    }
}
impl Kde {
    pub fn bandwidth(mut self, bw: f64) -> Self {
        self.bandwidth = Some(bw);
        self
    }
    pub fn adjust(mut self, f: f64) -> Self {
        self.adjust = f;
        self
    }
    pub fn points(mut self, n: usize) -> Self {
        self.points = n;
        self
    }
    pub fn cut(mut self, n: f64) -> Self {
        self.cut = n;
        self
    }
    pub fn clip(mut self, a: f64, b: f64) -> Self {
        self.clip = Some((a, b));
        self
    }
    /// Gaussian KDE with robust Silverman bandwidth. Clipping restricts
    /// the evaluation grid and does not renormalize the density.
    pub fn compute(&self, data: &[f64]) -> Result<Vec<Point>> {
        let values = sorted(data)?;
        let s = Summary::from_sorted(&values);
        let robust = s.iqr() / 1.349;
        let scale = if robust > 0. {
            robust.min(s.std_dev)
        } else {
            s.std_dev
        };
        let h = self
            .bandwidth
            .unwrap_or_else(|| 0.9 * scale * (s.count as f64).powf(-0.2))
            * self.adjust;
        if h <= 0. || !h.is_finite() {
            return Err(Error::invalid(
                "KDE needs a positive bandwidth for constant data",
            ));
        }
        if !(2..=1_000_000).contains(&self.points) || self.cut < 0. || !self.cut.is_finite() {
            return Err(Error::invalid("invalid KDE grid or cut"));
        }
        let (mut a, mut b) = (s.min - self.cut * h, s.max + self.cut * h);
        if let Some((lo, hi)) = self.clip {
            if !lo.is_finite() || !hi.is_finite() || lo >= hi {
                return Err(Error::InvalidRange);
            }
            a = a.max(lo);
            b = b.min(hi);
        }
        if a >= b || !(b - a).is_finite() {
            return Err(Error::InvalidRange);
        }
        let norm = s.count as f64 * h * std::f64::consts::TAU.sqrt();
        Ok((0..self.points)
            .map(|i| {
                let x = a + (b - a) * i as f64 / (self.points - 1) as f64;
                let density = values
                    .iter()
                    .map(|&v| (-0.5 * ((v - x) / h).powi(2)).exp())
                    .sum::<f64>()
                    / norm;
                (x, density)
            })
            .collect())
    }
}

/// Empirical CDF. Tied observations are accumulated before each jump.
pub fn ecdf(data: &[f64]) -> Result<Vec<Point>> {
    let v = sorted(data)?;
    let mut line = vec![(v[0], 0.)];
    for (i, &x) in v.iter().enumerate() {
        if v.get(i + 1) != Some(&x) {
            line.push((x, (i + 1) as f64 / v.len() as f64));
        }
    }
    Ok(line)
}
pub fn ecdf_layer(data: &[f64]) -> Result<Layer> {
    marks::line(ecdf(data)?, Some(Step::After))
}
pub fn rug(data: &[f64]) -> Result<Layer> {
    let x = sorted(data)?;
    let bounds = Bounds::new((x[0], x[x.len() - 1]), Domain::empty());
    Ok(Layer::new(bounds, move |area| {
        let r = area.rect;
        for &v in &x {
            let p = area.px(v);
            area.canvas.line(
                (p, r.bottom()),
                (p, r.bottom() - r.h * 0.055),
                area.style.stroke(),
            );
        }
        Ok(())
    }))
}
