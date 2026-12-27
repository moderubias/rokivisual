use crate::{Color, Error, Number, Paint, Result};
use jiff::{
    Timestamp,
    civil::{Date, DateTime},
    fmt::strtime,
    tz::Offset,
};
use std::{ops::RangeInclusive, sync::Arc};

/// Calendar dates are interpreted as midnight UTC.
impl Number for Date {
    fn to_f64(self) -> f64 {
        self.at(0, 0, 0, 0).to_f64()
    }
}
impl Number for DateTime {
    fn to_f64(self) -> f64 {
        Offset::UTC
            .to_timestamp(self)
            .map_or(f64::NAN, Number::to_f64)
    }
}
impl Number for Timestamp {
    fn to_f64(self) -> f64 {
        self.as_second() as f64 + self.subsec_nanosecond() as f64 / 1e9
    }
}

/// Parse a calendar date written as YYYY-MM-DD.
pub fn date(iso: &str) -> Result<Date> {
    Date::strptime("%Y-%m-%d", iso).map_err(|_| Error::invalid(format!("invalid ISO date: {iso}")))
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Scale {
    #[default]
    Linear,
    Log10,
    Log2,
    Ln,
    Sqrt,
    /// sign(x) * ln(1 + abs(x) / threshold)
    SymLog(f64),
}

impl Scale {
    pub fn map(self, x: f64) -> f64 {
        match self {
            Self::Linear => x,
            Self::Log10 => x.log10(),
            Self::Log2 => x.log2(),
            Self::Ln => x.ln(),
            Self::Sqrt => x.sqrt(),
            Self::SymLog(t) => x.signum() * (x.abs() / t).ln_1p(),
        }
    }
    pub fn inverse(self, x: f64) -> f64 {
        match self {
            Self::Linear => x,
            Self::Log10 => 10f64.powf(x),
            Self::Log2 => x.exp2(),
            Self::Ln => x.exp(),
            Self::Sqrt => x * x,
            Self::SymLog(t) => x.signum() * x.abs().exp_m1() * t,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Domain {
    pub lo: f64,
    pub hi: f64,
}
impl Domain {
    pub fn new(lo: f64, hi: f64) -> Self {
        Self { lo, hi }
    }
    pub fn empty() -> Self {
        Self::new(f64::INFINITY, f64::NEG_INFINITY)
    }
    pub fn include(&mut self, v: f64) {
        if v.is_finite() {
            self.lo = self.lo.min(v);
            self.hi = self.hi.max(v);
        }
    }
    pub fn extend(&mut self, other: Self) {
        if other.lo <= other.hi {
            self.include(other.lo);
            self.include(other.hi);
        }
    }
    pub fn span(self) -> f64 {
        self.hi - self.lo
    }
    pub fn is_empty(self) -> bool {
        self.lo > self.hi
    }
}
impl From<(f64, f64)> for Domain {
    fn from((a, b): (f64, f64)) -> Self {
        Self::new(a, b)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Mapping {
    pub scale: Scale,
    pub mapped: Domain,
    pub inverted: bool,
}
impl Mapping {
    pub fn fraction(self, v: f64) -> f64 {
        let f = (self.scale.map(v) - self.mapped.lo) / self.mapped.span();
        if self.inverted { 1. - f } else { f }
    }
    pub fn value(self, frac: f64) -> f64 {
        let f = if self.inverted { 1. - frac } else { frac };
        self.scale.inverse(self.mapped.lo + f * self.mapped.span())
    }
    pub fn bounds(self) -> (f64, f64) {
        (self.value(0.), self.value(1.))
    }
}

#[derive(Clone, Default)]
pub enum Format {
    #[default]
    Auto,
    Fixed(usize),
    Scientific(usize),
    Percent(usize),
    Currency(String, usize),
    Si,
    Date(String),
    Custom(Arc<dyn Fn(f64) -> String + Send + Sync>),
}
impl<F: Fn(f64) -> String + Send + Sync + 'static> From<F> for Format {
    fn from(f: F) -> Self {
        Self::Custom(Arc::new(f))
    }
}

impl Format {
    pub fn date(fmt: impl Into<String>) -> Self {
        Self::Date(fmt.into())
    }
    pub fn currency(prefix: impl Into<String>, decimals: usize) -> Self {
        Self::Currency(prefix.into(), decimals)
    }
    pub fn format(&self, v: f64, step: f64) -> Result<String> {
        let precision = |d: usize| {
            if d > 32 {
                Err(Error::invalid("at most 32 fractional digits are supported"))
            } else {
                Ok(d)
            }
        };
        Ok(match self {
            Self::Auto => label(v, step),
            Self::Fixed(d) => format!("{v:.prec$}", prec = precision(*d)?),
            Self::Scientific(d) => format!("{v:.prec$e}", prec = precision(*d)?),
            Self::Percent(d) => format!("{:.prec$}%", v * 100., prec = precision(*d)?),
            Self::Currency(prefix, d) => format!("{prefix}{v:.prec$}", prec = precision(*d)?),
            Self::Si => {
                let power = if v == 0. {
                    0
                } else {
                    (v.abs().log10() / 3.).floor().clamp(-8., 8.) as i32
                };
                let unit = [
                    "y", "z", "a", "f", "p", "n", "µ", "m", "", "k", "M", "G", "T", "P", "E", "Z",
                    "Y",
                ][(power + 8) as usize];
                let mult = 10f64.powi(3 * power);
                format!("{}{unit}", label(v / mult, step / mult))
            }
            Self::Date(pattern) => {
                if !v.is_finite() {
                    return Err(Error::InvalidRange);
                }
                let dt = Timestamp::new(v.trunc() as i64, (v.fract() * 1e9).round() as i32)
                    .map_err(|_| Error::InvalidRange)?;
                strtime::format(pattern, dt)
                    .map_err(|e| Error::invalid(format!("invalid UTC format: {e}")))?
            }
            Self::Custom(f) => f(v),
        })
    }
}

/// Axis configuration is independent of the plotted series.
#[derive(Clone)]
pub struct Axis {
    pub label: String,
    pub label_color: Option<Color>,
    pub tick_color: Option<Color>,
    pub grid: Option<Paint>,
    pub tick_length: f64,
    pub math: bool,
    pub scale: Scale,
    pub limits: Option<(f64, f64)>,
    pub padding: f64,
    pub inverted: bool,
    pub visible: bool,
    pub show_labels: bool,
    pub rotation: f64,
    pub ticks: Option<Vec<(f64, String)>>,
    pub tick_count: Option<usize>,
    pub tick_step: Option<f64>,
    pub format: Format,
    pub minor: usize,
}
impl Default for Axis {
    fn default() -> Self {
        Self {
            label: String::new(),
            label_color: None,
            tick_color: None,
            grid: None,
            tick_length: 0.,
            math: false,
            scale: Scale::Linear,
            limits: None,
            padding: 0.05,
            inverted: false,
            visible: true,
            show_labels: true,
            rotation: 0.,
            ticks: None,
            tick_count: None,
            tick_step: None,
            format: Format::Auto,
            minor: 0,
        }
    }
}
impl Axis {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.math = false;
        self.label = text.into();
        self
    }
    /// Render this label as LaTeX math using the optional math feature.
    pub fn math_label(mut self, formula: impl Into<String>) -> Self {
        self.label = formula.into();
        self.math = true;
        self
    }
    /// Override both tick and label colors, e.g. to match a secondary series.
    pub fn color(mut self, c: impl Into<Color>) -> Self {
        let c = c.into();
        self.tick_color = Some(c);
        self.label_color = Some(c);
        self
    }
    pub fn label_color(mut self, c: impl Into<Color>) -> Self {
        self.label_color = Some(c.into());
        self
    }
    pub fn tick_color(mut self, c: impl Into<Color>) -> Self {
        self.tick_color = Some(c.into());
        self
    }
    /// Draw major grid lines on this axis with the supplied stroke.
    pub fn grid(mut self, stroke: Paint) -> Self {
        self.grid = Some(stroke);
        self
    }
    /// Positive tick lengths point inward. Negative lengths point outward.
    pub fn tick_length(mut self, px: f64) -> Self {
        self.tick_length = px;
        self
    }
    pub fn scale(mut self, scale: Scale) -> Self {
        self.scale = scale;
        self
    }
    pub fn range<N: Number>(mut self, range: RangeInclusive<N>) -> Self {
        self.limits = Some((range.start().to_f64(), range.end().to_f64()));
        self
    }
    pub fn padding(mut self, f: f64) -> Self {
        self.padding = f;
        self
    }
    pub fn inverted(mut self, on: bool) -> Self {
        self.inverted = on;
        self
    }
    pub fn visible(mut self, on: bool) -> Self {
        self.visible = on;
        self
    }
    pub fn labels(mut self, on: bool) -> Self {
        self.show_labels = on;
        self
    }
    pub fn rotate(mut self, degrees: f64) -> Self {
        self.rotation = degrees;
        self
    }
    pub fn ticks<N: Number, S: ToString>(
        mut self,
        ticks: impl IntoIterator<Item = (N, S)>,
    ) -> Self {
        self.ticks = Some(
            ticks
                .into_iter()
                .map(|(x, t)| (x.to_f64(), t.to_string()))
                .collect(),
        );
        self
    }
    pub fn tick_count(mut self, n: usize) -> Self {
        self.tick_count = Some(n);
        self
    }
    pub fn tick_step(mut self, step: f64) -> Self {
        self.tick_step = Some(step);
        self
    }
    pub fn minor_ticks(mut self, n: usize) -> Self {
        self.minor = n;
        self
    }
    pub fn format(mut self, format: impl Into<Format>) -> Self {
        self.format = format.into();
        self
    }
    pub fn mapping(&self, data: Domain) -> Result<Mapping> {
        if let Some(paint) = self.grid {
            paint.validate()?;
        }
        if self.tick_color == Some(Color::Invalid) || self.label_color == Some(Color::Invalid) {
            return Err(Error::invalid("invalid axis color"));
        }
        if !self.tick_length.is_finite()
            || self.minor > 100
            || !self.rotation.is_finite()
            || !(0.0..=100.0).contains(&self.padding)
            || self.tick_count.is_some_and(|n| !(1..=1000).contains(&n))
            || self.tick_step.is_some_and(|d| d <= 0. || !d.is_finite())
        {
            return Err(Error::invalid("invalid padding, rotation or tick spacing"));
        }
        if let Scale::SymLog(t) = self.scale
            && (t <= 0. || !t.is_finite())
        {
            return Err(Error::invalid("symlog threshold must be positive"));
        }
        let d = self.limits.map(Domain::from).unwrap_or(data);
        if d.is_empty() {
            return Err(if self.limits.is_none() {
                Error::Empty
            } else {
                Error::InvalidRange
            });
        }
        let mut mapped = Domain::new(self.scale.map(d.lo), self.scale.map(d.hi));
        if !mapped.span().is_finite() {
            return Err(Error::invalid(
                "axis domain is outside its scale (log axes require positive values)",
            ));
        }
        if self.limits.is_none() {
            let pad = if mapped.lo == mapped.hi {
                match self.scale {
                    Scale::Linear | Scale::Sqrt => (mapped.lo.abs() * 0.05).max(0.5),
                    _ => 0.5,
                }
            } else {
                mapped.span() * self.padding
            };
            mapped.lo -= pad;
            mapped.hi += pad;
            if self.scale == Scale::Sqrt {
                mapped.lo = mapped.lo.max(0.);
            }
        }
        if mapped.span() <= 0.
            || !mapped.span().is_finite()
            || !self.scale.inverse(mapped.lo).is_finite()
            || !self.scale.inverse(mapped.hi).is_finite()
        {
            return Err(Error::InvalidRange);
        }
        Ok(Mapping {
            scale: self.scale,
            mapped,
            inverted: self.inverted,
        })
    }

    /// Positions in normalized screen order and fully formatted text.
    pub fn locate(&self, map: Mapping, target: usize) -> Result<Vec<(f64, String)>> {
        if !self.visible {
            return Ok(Vec::new());
        }
        if let Some(ticks) = &self.ticks {
            return Ok(ticks
                .iter()
                .filter_map(|(v, s)| {
                    let p = map.fraction(*v);
                    (-1e-10..=1. + 1e-10).contains(&p).then(|| (p, s.clone()))
                })
                .collect());
        }
        let count = self.tick_count.unwrap_or(target).clamp(1, 1000);
        let unit = map.mapped.span() / count as f64;
        let time = matches!(self.format, Format::Date(_)) && self.scale == Scale::Linear;
        let mut step = if let Some(step) = self.tick_step {
            step
        } else if time {
            time_step(unit)?
        } else {
            nice_step(unit)?
        };
        if self.tick_step.is_none()
            && matches!(self.scale, Scale::Log10 | Scale::Log2 | Scale::Ln)
            && map.mapped.span() >= 1.
        {
            step = step.ceil().max(1.);
        }
        let positions = if time && self.tick_step.is_none() && unit > 14. * 86400. {
            calendar_ticks(map.mapped, unit)?
        } else {
            let first = (map.mapped.lo / step).ceil();
            let n = (map.mapped.span() / step).ceil();
            if n > 10000. || !first.is_finite() {
                return Err(Error::invalid("axis would generate too many ticks"));
            }
            (0..=n as usize)
                .map(|i| (first + i as f64) * step)
                .filter(|v| *v <= map.mapped.hi)
                .collect()
        };
        let mut ticks = Vec::new();
        for pos in positions {
            let v = self.scale.inverse(pos);
            let resolution = if self.scale == Scale::Linear {
                step
            } else {
                (v - self.scale.inverse(pos - step)).abs()
            };
            let s = self.format.format(v, resolution)?;
            let p = map.fraction(v);
            if p.is_finite()
                && ticks
                    .last()
                    .is_none_or(|(prev, _): &(f64, String)| (prev - p).abs() > 1e-12)
            {
                ticks.push((p, s));
            }
        }
        Ok(ticks)
    }
}

pub fn nice_step(unit: f64) -> Result<f64> {
    let base = 10f64.powf(unit.log10().floor());
    [1., 2., 2.5, 5., 10.]
        .into_iter()
        .map(|f| f * base)
        .filter(|&v| v > 0. && v.is_finite())
        .min_by(|a, b| (a / unit).ln().abs().total_cmp(&(b / unit).ln().abs()))
        .ok_or(Error::InvalidRange)
}
fn time_step(unit: f64) -> Result<f64> {
    if unit < 1. || unit > 14. * 86400. {
        return nice_step(unit);
    }
    Ok([
        1., 2., 5., 10., 15., 30., 60., 120., 300., 600., 900., 1800., 3600., 7200., 10800.,
        21600., 43200., 86400., 172800., 259200., 604800., 1209600.,
    ]
    .into_iter()
    .find(|&s| s >= unit)
    .unwrap_or(1209600.))
}
fn calendar_ticks(domain: Domain, unit: f64) -> Result<Vec<f64>> {
    let start = Offset::UTC.to_datetime(
        Timestamp::from_second(domain.lo.floor() as i64).map_err(|_| Error::InvalidRange)?,
    );
    let end = Offset::UTC.to_datetime(
        Timestamp::from_second(domain.hi.floor() as i64).map_err(|_| Error::InvalidRange)?,
    );
    let month_index = |t: DateTime| i32::from(t.year()) * 12 + i32::from(t.month()) - 1;
    let months = unit / (30.4375 * 86400.);
    let step = if months <= 12. {
        [1, 2, 3, 6, 12]
            .into_iter()
            .find(|&v| v as f64 >= months)
            .unwrap_or(12)
    } else {
        12 * nice_step(months / 12.)? as i32
    };
    let mut m = month_index(start);
    m += (-m).rem_euclid(step);
    let mut ticks = Vec::new();
    for _ in 0..=1002 {
        if m > month_index(end) {
            break;
        }
        let date = Date::new(m.div_euclid(12) as i16, m.rem_euclid(12) as i8 + 1, 1)
            .map_err(|_| Error::InvalidRange)?;
        let v = date.to_f64();
        if v > domain.hi {
            break;
        }
        if v >= domain.lo {
            ticks.push(v);
        }
        m += step;
    }
    Ok(ticks)
}

/// Increase precision for small differences on top of a large offset.
pub fn label(v: f64, step: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let exponent = step.abs().log10().floor();
    if !(0.001..1e6).contains(&v.abs()) {
        let digits = (v.abs().log10().floor() - exponent + 1.).clamp(3., 16.) as usize;
        format!("{v:.digits$e}")
    } else {
        let digits = (1. - exponent).clamp(6., 20.) as usize;
        format!("{v:.digits$}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    }
}
