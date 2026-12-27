use crate::{
    Kde, Summary,
    distribution::{percentile, sorted},
    estimate::Sampler,
};
use rokivisual_core::*;
use rokivisual_plot::{Bounds, Key, Layer, PlotArea};

#[derive(Clone, Copy, Debug)]
pub enum Distribution {
    Box,
    Boxen,
    Violin(Kde),
    Strip { jitter: f64, seed: u64 },
    Swarm,
}

#[derive(Clone, Debug)]
pub struct BoxStats {
    pub summary: Summary,
    pub whiskers: (f64, f64),
    pub outliers: Vec<f64>,
}
impl BoxStats {
    /// Tukey whiskers end at observed values within 1.5 IQR of the box.
    pub fn from_data(data: &[f64]) -> Result<Self> {
        let v = sorted(data)?;
        Ok(Self::from_sorted(&v))
    }
    fn from_sorted(v: &[f64]) -> Self {
        let summary = Summary::from_sorted(v);
        let range = summary.iqr() * 1.5;
        let lo = v.partition_point(|x| *x < summary.q1 - range);
        let hi = v.partition_point(|x| *x <= summary.q3 + range);
        let outliers = v[..lo].iter().chain(&v[hi..]).copied().collect();
        Self {
            summary,
            whiskers: (v[lo], v[hi - 1]),
            outliers,
        }
    }
}
pub fn category(i: usize, data: &[f64], kind: Distribution) -> Result<Layer> {
    let v = sorted(data)?;
    let b = BoxStats::from_sorted(&v);
    let s = b.summary;
    let x = i as f64;
    let mut bounds = Bounds::new((x - 0.5, x + 0.5), (s.min, s.max));
    let mut violin = Vec::new();
    if let Distribution::Violin(kde) = kind {
        let density = kde.compute(&v)?;
        let peak = density.iter().map(|p| p.1).fold(0., f64::max);
        if peak == 0. || !peak.is_finite() {
            return Err(Error::InvalidRange);
        }
        for &(value, d) in &density {
            bounds.y.include(value);
            violin.push((x - 0.42 * d / peak, value));
        }
        violin.extend(density.iter().rev().map(|&(y, d)| (x + 0.42 * d / peak, y)));
    }
    if let Distribution::Strip { jitter, .. } = kind
        && !(0.0..=0.5).contains(&jitter)
    {
        return Err(Error::invalid("jitter must be in [0,0.5]"));
    }
    let key = if matches!(kind, Distribution::Strip { .. } | Distribution::Swarm) {
        Key::Dot
    } else {
        Key::Patch
    };
    Ok(Layer::new(bounds, move |area| {
        let style = area.style;
        let stroke = Paint::stroke(style.color, style.width * 0.75).opacity(style.opacity);
        let fill = Paint::fill(style.fill.mix(area.theme.panel, 0.44))
            .edge(style.color, style.width * 0.7)
            .opacity(style.opacity);
        let line = Paint::stroke(area.theme.ink, style.width * 0.9);
        match kind {
            Distribution::Box => {
                for (value, q) in [(b.whiskers.0, s.q1), (b.whiskers.1, s.q3)] {
                    area.line((x, value), (x, q), stroke);
                    area.line((x - 0.15, value), (x + 0.15, value), stroke);
                }
                area.rect((x - 0.28, s.q1), (x + 0.28, s.q3), fill);
                area.canvas.tooltip(format!(
                    "Q1 {}  median {}  Q3 {}",
                    label(s.q1, 1.),
                    label(s.median, 1.),
                    label(s.q3, 1.)
                ));
                area.line((x - 0.28, s.median), (x + 0.28, s.median), line);
                for &value in &b.outliers {
                    area.circle((x, value), style.marker_size * 0.78, stroke);
                    area.canvas.tooltip(value.to_string());
                }
            }
            Distribution::Boxen => {
                let levels = (v.len() / 8).max(1).ilog2().max(1);
                for j in (0..levels).rev() {
                    let p = 0.25 / 2f64.powi(j as i32);
                    let w = 0.34 / (j + 1) as f64;
                    area.rect(
                        (x - w, percentile(&v, p)),
                        (x + w, percentile(&v, 1. - p)),
                        fill,
                    );
                }
                area.line((x - 0.34, s.median), (x + 0.34, s.median), line);
            }
            Distribution::Violin(_) => {
                area.polygon(violin.iter().copied(), fill);
                area.line(
                    (x, b.whiskers.0),
                    (x, b.whiskers.1),
                    Paint::stroke(area.theme.ink, 1.2),
                );
                area.line((x, s.q1), (x, s.q3), Paint::stroke(area.theme.ink, 5.));
                area.circle(
                    (x, s.median),
                    3.,
                    Paint::fill(area.theme.panel).edge(area.theme.ink, 1.),
                );
                area.canvas
                    .tooltip(format!("Median {}", label(s.median, 1.)));
            }
            Distribution::Strip { jitter, seed } => {
                let mut rng = Sampler(seed.wrapping_add(i as u64));
                for &value in &v {
                    let p = area.project((x + (rng.fraction() * 2. - 1.) * jitter, value));
                    dot(area, p, value, style.marker_size);
                }
            }
            Distribution::Swarm => {
                let mut radius = style.marker_size;
                let ys: Vec<_> = v.iter().map(|&y| area.py(y)).collect();
                let width = (area.px(x + 0.45) - area.px(x)).abs();
                let offsets = loop {
                    if let Some(dx) = pack(&ys, width, radius) {
                        break dx;
                    }
                    radius *= 0.86;
                    if radius < 0.7 {
                        return Err(Error::invalid(
                            "swarm cannot fit at this size, increase the panel or use a strip plot",
                        ));
                    }
                };
                for ((&value, y), dx) in v.iter().zip(ys).zip(offsets) {
                    dot(area, (area.px(x) + dx, y), value, radius);
                }
            }
        }
        Ok(())
    })
    .key(key))
}
fn dot(a: &mut PlotArea<'_>, p: Point, value: f64, r: f64) {
    let paint = a.style.patch().edge(a.theme.panel, 0.7);
    a.canvas
        .symbol(p, a.style.marker.unwrap_or(Marker::Circle), r, paint);
    a.canvas.tooltip(label(value, 1.));
}

/// Place points on a pixel grid, always trying the center first.
/// Y coordinates are sorted, so only a sliding neighborhood can collide.
fn pack(ys: &[f64], width: f64, r: f64) -> Option<Vec<f64>> {
    let distance = 2. * r + 0.7;
    let mut dx: Vec<f64> = Vec::new();
    let mut start = 0;
    for (i, &y) in ys.iter().enumerate() {
        while start < i && (y - ys[start]).abs() >= distance {
            start += 1;
        }
        let slots = (width / distance).floor() as usize;
        let offset = (0..=2 * slots)
            .map(|k| {
                if k % 2 == 0 {
                    (k / 2) as f64 * distance
                } else {
                    -((k / 2 + 1) as f64) * distance
                }
            })
            .find(|&x| (start..i).all(|j| (x - dx[j]).hypot(y - ys[j]) >= distance - 1e-8))?;
        dx.push(offset);
    }
    Some(dx)
}
