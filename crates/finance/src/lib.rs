#![doc = include_str!("../README.md")]
//! Financial indicators and OHLC chart layers for Rokivisual.
#![forbid(unsafe_code)]
mod indicators;
pub use indicators::*;

use rokivisual_core::*;
use rokivisual_plot::{Bounds, Key, Layer};

/// OHLC values at an explicit time. Times may be numeric, dates or UTC timestamps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candle {
    pub time: f64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: Option<f64>,
}
impl Candle {
    pub fn new(time: impl Number, open: f64, high: f64, low: f64, close: f64) -> Self {
        Self {
            time: time.to_f64(),
            open,
            high,
            low,
            close,
            volume: None,
        }
    }
    pub fn volume(mut self, n: f64) -> Self {
        self.volume = Some(n);
        self
    }
    pub fn rising(&self) -> bool {
        self.close >= self.open
    }
}
impl From<&Candle> for Candle {
    fn from(c: &Candle) -> Self {
        *c
    }
}
impl<N: Number> From<(N, f64, f64, f64, f64)> for Candle {
    fn from((t, o, h, l, c): (N, f64, f64, f64, f64)) -> Self {
        Self::new(t, o, h, l, c)
    }
}
impl<N: Number> From<(N, f64, f64, f64, f64, f64)> for Candle {
    fn from((t, o, h, l, c, v): (N, f64, f64, f64, f64, f64)) -> Self {
        Self::new(t, o, h, l, c).volume(v)
    }
}
pub fn validate(data: &[Candle]) -> Result<()> {
    if data.is_empty() {
        return Err(Error::Empty);
    }
    for (i, c) in data.iter().enumerate() {
        if ![c.time, c.open, c.high, c.low, c.close]
            .iter()
            .all(|v| v.is_finite())
            || c.low > c.open.min(c.close)
            || c.high < c.open.max(c.close)
            || c.volume.is_some_and(|v| !v.is_finite() || v < 0.)
        {
            return Err(Error::invalid(format!(
                "invalid OHLC or volume at index {i}"
            )));
        }
        if i > 0 && c.time <= data[i - 1].time {
            return Err(Error::invalid(format!("time must increase at index {i}")));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CandleKind {
    Candle,
    Ohlc,
    Volume,
}
#[derive(Clone, Copy, Debug)]
pub struct CandleStyle {
    pub rising: Option<Color>,
    pub falling: Option<Color>,
    pub width: f64,
    pub wick: f64,
    pub hollow: bool,
}
impl Default for CandleStyle {
    fn default() -> Self {
        Self {
            rising: None,
            falling: None,
            width: 0.72,
            wick: 1.3,
            hollow: false,
        }
    }
}
impl CandleStyle {
    pub fn colors(mut self, rising: impl Into<Color>, falling: impl Into<Color>) -> Self {
        self.rising = Some(rising.into());
        self.falling = Some(falling.into());
        self
    }
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }
    pub fn hollow(mut self, on: bool) -> Self {
        self.hollow = on;
        self
    }
}

pub fn candles(data: Vec<Candle>, kind: CandleKind, style: CandleStyle) -> Result<Layer> {
    let names = data.iter().map(|c| label(c.time, 1.)).collect();
    labeled_candles(data, kind, style, names)
}

pub fn labeled_candles(
    data: Vec<Candle>,
    kind: CandleKind,
    style: CandleStyle,
    times: Vec<String>,
) -> Result<Layer> {
    validate(&data)?;
    check_len(data.len(), times.len(), "candle timestamps")?;
    if !style.width.is_finite()
        || !(0. < style.width && style.width <= 1.)
        || !style.wick.is_finite()
        || style.wick <= 0.
    {
        return Err(Error::invalid(
            "expected 0 < candle width <= 1 and positive wick thickness",
        ));
    }
    let step = data
        .windows(2)
        .map(|p| p[1].time - p[0].time)
        .reduce(f64::min)
        .unwrap_or(1.);
    let half = step * style.width / 2.;
    let mut bounds = Bounds::empty();
    for bar in &data {
        let (lo, hi) = if kind == CandleKind::Volume {
            (
                0.,
                bar.volume
                    .ok_or_else(|| Error::invalid("volume required for every candle"))?,
            )
        } else {
            (bar.low, bar.high)
        };
        bounds.include((bar.time - step * 0.5, lo));
        bounds.include((bar.time + step * 0.5, hi));
    }
    Ok(Layer::new(bounds, move |area| {
        for (bar, time) in data.iter().zip(&times) {
            let fill = if bar.rising() {
                style.rising.unwrap_or(area.theme.positive)
            } else {
                style.falling.unwrap_or(area.theme.negative)
            };
            let color = Paint::fill(fill).opacity(area.style.opacity);
            let line = Paint::stroke(fill, style.wick).opacity(area.style.opacity);
            let (left, x, right) = (
                area.px(bar.time - half),
                area.px(bar.time),
                area.px(bar.time + half),
            );
            if kind == CandleKind::Volume {
                let v = bar.volume.unwrap_or(0.);
                area.canvas.rect(
                    Rect::between((left, area.py(0.)), (right, area.py(v))),
                    color,
                );
                area.canvas
                    .tooltip(format!("{time}   Volume {}", label(v, 1.)));
                continue;
            }
            let (o, c) = (area.py(bar.open), area.py(bar.close));
            area.canvas
                .line((x, area.py(bar.low)), (x, area.py(bar.high)), line);
            match kind {
                CandleKind::Candle if (o - c).abs() < 0.8 => {
                    area.canvas.line((left, o), (right, o), line)
                }
                CandleKind::Candle => {
                    let paint = if style.hollow && bar.rising() {
                        Paint::fill(area.theme.panel)
                            .edge(fill, style.wick)
                            .opacity(area.style.opacity)
                    } else {
                        color
                    };
                    area.canvas
                        .rect(Rect::between((left, o), (right, c)), paint);
                }
                CandleKind::Ohlc => {
                    area.canvas.line((left, o), (x, o), line);
                    area.canvas.line((x, c), (right, c), line);
                }
                CandleKind::Volume => unreachable!(),
            }
            area.canvas.tooltip(format!(
                "{time}   O {}   H {}   L {}   C {}",
                label(bar.open, 1.),
                label(bar.high, 1.),
                label(bar.low, 1.),
                label(bar.close, 1.)
            ));
        }
        Ok(())
    })
    .key(Key::Patch))
}
