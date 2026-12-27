use crate::{Chart, Grid, chart, grid};
use rokivisual_core::*;
use rokivisual_finance::{self as fin, Candle, CandleKind, CandleStyle};

/// Numeric or UTC OHLC candles. Tuples use (time, open, high, low, close[, volume]).
pub fn candlestick(bars: impl IntoIterator<Item = impl Into<Candle>>) -> Chart {
    chart().candles(bars, CandleKind::Candle, CandleStyle::default())
}
/// Show open/high/low/close ticks in place of filled candle bodies.
pub fn ohlc(bars: impl IntoIterator<Item = impl Into<Candle>>) -> Chart {
    chart().candles(bars, CandleKind::Ohlc, CandleStyle::default())
}
/// Add a price-direction-colored volume panel. Every quote must supply volume.
pub fn volume(bars: impl IntoIterator<Item = impl Into<Candle>>) -> Chart {
    chart().candles(bars, CandleKind::Volume, CandleStyle::default())
}
impl Chart {
    /// Add OHLC, candle or volume marks with a configurable width and colors.
    pub fn candles(
        self,
        bars: impl IntoIterator<Item = impl Into<Candle>>,
        kind: CandleKind,
        style: CandleStyle,
    ) -> Self {
        self.try_layer(fin::candles(
            bars.into_iter().map(Into::into).collect(),
            kind,
            style,
        ))
    }
}

enum Study {
    Sma(usize),
    Ema(usize),
    Bands(usize, f64),
    Vwap,
    Volume,
    Rsi(usize),
    Macd(usize, usize, usize),
    Drawdown,
}

/// Price overlays and vertically aligned indicator panels. Call `build()`
/// to get an ordinary, fully composable grid.
pub struct Market {
    data: Vec<Candle>,
    studies: Vec<Study>,
    style: CandleStyle,
    kind: CandleKind,
    axis: Axis,
    price: Axis,
    compact: bool,
}
/// Configure a multi-panel price chart with overlays and aligned studies.
pub fn market(data: impl IntoIterator<Item = impl Into<Candle>>) -> Market {
    Market {
        data: data.into_iter().map(Into::into).collect(),
        studies: Vec::new(),
        style: CandleStyle::default(),
        kind: CandleKind::Candle,
        axis: Axis::new().padding(0.01),
        price: Axis::new().padding(0.06),
        compact: false,
    }
}
impl Market {
    /// Set up/down colors and wick and body geometry for price and volume.
    pub fn style(mut self, style: CandleStyle) -> Self {
        self.style = style;
        self
    }
    /// Show open/high/low/close ticks in place of filled candle bodies.
    pub fn ohlc(mut self) -> Self {
        self.kind = CandleKind::Ohlc;
        self
    }
    /// Configure the shared time axis. Use Unix seconds with calendar formatters.
    pub fn x_axis(mut self, a: Axis) -> Self {
        self.axis = a;
        self
    }
    /// Set limits, scale and formatting of the primary price panel.
    pub fn price_axis(mut self, a: Axis) -> Self {
        self.price = a;
        self
    }
    /// Equal spacing per observation. Retain the original time in each tick label.
    pub fn compact(mut self, on: bool) -> Self {
        self.compact = on;
        self
    }
    /// Overlay a simple moving average of closing prices.
    pub fn sma(mut self, n: usize) -> Self {
        self.studies.push(Study::Sma(n));
        self
    }
    /// Overlay an exponential moving average seeded by a simple moving average.
    pub fn ema(mut self, n: usize) -> Self {
        self.studies.push(Study::Ema(n));
        self
    }
    /// Overlay a moving mean and a band of k population standard deviations.
    pub fn bollinger(mut self, n: usize, k: f64) -> Self {
        self.studies.push(Study::Bands(n, k));
        self
    }
    /// Overlay cumulative volume-weighted typical price for one session.
    pub fn vwap(mut self) -> Self {
        self.studies.push(Study::Vwap);
        self
    }
    /// Add a price-direction-colored volume panel. Every quote must supply volume.
    pub fn volume(mut self) -> Self {
        self.studies.push(Study::Volume);
        self
    }
    /// Append a Wilder RSI panel spanning 0 to 100.
    pub fn rsi(mut self, n: usize) -> Self {
        self.studies.push(Study::Rsi(n));
        self
    }
    /// Append exponential moving average convergence/divergence, signal and histogram.
    pub fn macd(mut self, fast: usize, slow: usize, signal: usize) -> Self {
        self.studies.push(Study::Macd(fast, slow, signal));
        self
    }
    /// Append percentage drawdown from the running peak of positive closes.
    pub fn drawdown(mut self) -> Self {
        self.studies.push(Study::Drawdown);
        self
    }

    /// Compute all configured studies and return a regular grid.
    pub fn build(self) -> Chart<Grid> {
        self.compose().unwrap_or_else(|e| grid(1).fail(e))
    }
    fn compose(mut self) -> Result<Chart<Grid>> {
        fin::validate(&self.data)?;
        let times = self
            .data
            .iter()
            .map(|c| self.axis.format.format(c.time, 1.))
            .collect::<Result<Vec<_>>>()?;
        if self.compact {
            let stride = self
                .data
                .len()
                .div_ceil(self.axis.tick_count.unwrap_or(9).max(1));
            let mut labels = Vec::new();
            for (i, candle) in self.data.iter_mut().enumerate() {
                if i % stride == 0 {
                    labels.push((i, times[i].clone()));
                }
                candle.time = i as f64;
            }
            self.axis = self.axis.ticks(labels);
        }
        let x: Vec<_> = self.data.iter().map(|c| c.time).collect();
        let prices: Vec<_> = self.data.iter().map(|c| c.close).collect();
        let mut price = chart()
            .try_layer(fin::labeled_candles(
                self.data.clone(),
                self.kind,
                self.style,
                times.clone(),
            ))
            .y_axis(self.price);
        let mut panels = Vec::new();
        for study in self.studies {
            match study {
                Study::Sma(n) => {
                    price = price
                        .line(&x, fin::sma(&prices, n)?)
                        .label(format!("SMA {n}"))
                        .width(1.9)
                }
                Study::Ema(n) => {
                    price = price
                        .line(&x, fin::ema(&prices, n)?)
                        .label(format!("EMA {n}"))
                        .width(1.9)
                }
                Study::Vwap => {
                    price = price
                        .line(&x, fin::vwap(&self.data)?)
                        .label("VWAP")
                        .width(1.9)
                }
                Study::Bands(n, k) => {
                    let b = fin::bollinger(&prices, n, k)?;
                    price = price
                        .fill_between(&x, b.lower, b.upper)
                        .opacity(0.16)
                        .label(format!("BB {n} · {k}σ"))
                        .line(&x, b.middle)
                        .link_previous()
                        .width(1.4)
                        .dash(Dash::Dashed);
                }
                Study::Volume => panels.push(
                    chart()
                        .try_layer(fin::labeled_candles(
                            self.data.clone(),
                            CandleKind::Volume,
                            self.style,
                            times.clone(),
                        ))
                        .y_format(Format::Si)
                        .y_label("Volume"),
                ),
                Study::Rsi(n) => panels.push(
                    chart()
                        .line(&x, fin::rsi(&prices, n)?)
                        .y_range(0..=100)
                        .y_ticks([(0, "0"), (30, "30"), (70, "70"), (100, "100")])
                        .y_label(format!("RSI {n}"))
                        .hspan(30..=70)
                        .opacity(0.08),
                ),
                Study::Macd(f, s, a) => {
                    let lines = fin::macd(&prices, f, s, a)?;
                    let width = x
                        .windows(2)
                        .map(|p| p[1] - p[0])
                        .reduce(f64::min)
                        .unwrap_or(1.)
                        * 0.72;
                    panels.push(
                        chart()
                            .bars(&x, lines.histogram, width)
                            .opacity(0.42)
                            .line(&x, lines.line)
                            .label("MACD")
                            .width(1.6)
                            .line(&x, lines.signal)
                            .label("Signal")
                            .width(1.6),
                    );
                }
                Study::Drawdown => panels.push(
                    chart()
                        .area(&x, fin::drawdown(&prices)?)
                        .color("#ce5055")
                        .opacity(0.6)
                        .y_format(Format::Percent(1))
                        .y_label("Drawdown"),
                ),
            }
        }
        let n = panels.len();
        let mut result = grid(1)
            .share_x()
            .panel(price.x_axis(self.axis.clone().labels(n == 0)));
        for (i, p) in panels.into_iter().enumerate() {
            result = result.panel(p.x_axis(self.axis.clone().labels(i + 1 == n)));
        }
        Ok(result
            .heights(std::iter::once(2.4).chain(std::iter::repeat_n(1., n)))
            .size(1050, 440 + n as u32 * 185))
    }
}
