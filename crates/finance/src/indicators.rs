//! Indicators are aligned to the input. Warm-up slots are NaN. A nonfinite
//! measurement starts a new independent run.
use crate::Candle;
use rokivisual_core::{Error, Result};

fn period(n: usize) -> Result<()> {
    if n == 0 {
        Err(Error::invalid("indicator window cannot be zero"))
    } else {
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct Bands {
    pub lower: Vec<f64>,
    pub middle: Vec<f64>,
    pub upper: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct Macd {
    pub line: Vec<f64>,
    pub signal: Vec<f64>,
    pub histogram: Vec<f64>,
}

/// Rolling mean and population variance. Centered updates avoid the loss
/// of precision in E[x²] - E[x]² on series with a large offset.
fn moments(data: &[f64], window: usize) -> Result<(Vec<f64>, Vec<f64>)> {
    period(window)?;
    let mut means = vec![f64::NAN; data.len()];
    let mut stddev = means.clone();
    let (mut n, mut mean, mut m2) = (0usize, 0., 0.);
    for (i, &v) in data.iter().enumerate() {
        if !v.is_finite() {
            n = 0;
            mean = 0.;
            m2 = 0.;
            continue;
        }
        if n == window {
            let removed = data[i - window];
            n -= 1;
            if n == 0 {
                mean = 0.;
                m2 = 0.;
            } else {
                let d = removed - mean;
                mean -= d / n as f64;
                m2 -= d * (removed - mean);
            }
        }
        n += 1;
        let d = v - mean;
        mean += d / n as f64;
        m2 += d * (v - mean);
        if n == window {
            means[i] = mean;
            stddev[i] = (m2 / n as f64).max(0.).sqrt();
        }
    }
    Ok((means, stddev))
}
pub fn sma(data: &[f64], window: usize) -> Result<Vec<f64>> {
    Ok(moments(data, window)?.0)
}
pub fn rolling_std(data: &[f64], window: usize) -> Result<Vec<f64>> {
    Ok(moments(data, window)?.1)
}

/// Population standard deviation bands around the rolling mean.
pub fn bollinger(data: &[f64], window: usize, k: f64) -> Result<Bands> {
    if !k.is_finite() || k < 0. {
        return Err(Error::invalid("band multiplier must be nonnegative"));
    }
    let (middle, stddev) = moments(data, window)?;
    let mut lower = Vec::with_capacity(data.len());
    let mut upper = Vec::with_capacity(data.len());
    for (&m, d) in middle.iter().zip(stddev) {
        lower.push(m - d * k);
        upper.push(m + d * k);
    }
    Ok(Bands {
        lower,
        middle,
        upper,
    })
}

fn smooth(data: &[f64], window: usize, alpha: f64) -> Result<Vec<f64>> {
    period(window)?;
    let mut result = vec![f64::NAN; data.len()];
    let (mut avg, mut count) = (0., 0);
    for (i, &v) in data.iter().enumerate() {
        if !v.is_finite() {
            avg = 0.;
            count = 0;
            continue;
        }
        if count < window {
            count += 1;
            avg += (v - avg) / count as f64;
        } else {
            avg += alpha * (v - avg);
        }
        if count == window {
            result[i] = avg;
        }
    }
    Ok(result)
}
/// SMA seed, followed by alpha = 2 / (window + 1).
pub fn ema(data: &[f64], window: usize) -> Result<Vec<f64>> {
    smooth(data, window, 2. / (window as f64 + 1.))
}
/// Wilder's smoothing. A fully flat window is assigned 50.
pub fn rsi(data: &[f64], window: usize) -> Result<Vec<f64>> {
    period(window)?;
    let mut up = vec![f64::NAN; data.len()];
    let mut down = up.clone();
    for (i, pair) in data.windows(2).enumerate() {
        let d = pair[1] - pair[0];
        if d.is_finite() {
            up[i + 1] = d.max(0.);
            down[i + 1] = (-d).max(0.);
        }
    }
    let a = 1. / window as f64;
    let gains = smooth(&up, window, a)?;
    let losses = smooth(&down, window, a)?;
    Ok(gains
        .into_iter()
        .zip(losses)
        .map(|(g, l)| if g + l == 0. { 50. } else { 100. * g / (g + l) })
        .collect())
}

pub fn macd(data: &[f64], fast: usize, slow: usize, signal: usize) -> Result<Macd> {
    if fast >= slow {
        return Err(Error::invalid(
            "MACD fast window must be shorter than slow window",
        ));
    }
    let line: Vec<_> = ema(data, fast)?
        .into_iter()
        .zip(ema(data, slow)?)
        .map(|(a, b)| a - b)
        .collect();
    let signal = ema(&line, signal)?;
    let histogram = line.iter().zip(&signal).map(|(a, b)| a - b).collect();
    Ok(Macd {
        line,
        signal,
        histogram,
    })
}

/// Relative loss since the highest observation. Inputs must be positive.
pub fn drawdown(data: &[f64]) -> Result<Vec<f64>> {
    let mut peak = 0.0f64;
    data.iter()
        .map(|&v| {
            if !v.is_finite() {
                peak = 0.;
                return Ok(f64::NAN);
            }
            if v <= 0. {
                return Err(Error::invalid("drawdown requires positive prices"));
            }
            peak = peak.max(v);
            Ok(v / peak - 1.)
        })
        .collect()
}
/// One-period fractional changes (0.01 denotes 1%).
pub fn returns(data: &[f64]) -> Vec<f64> {
    let mut out = vec![f64::NAN; data.len()];
    for (i, p) in data.windows(2).enumerate() {
        if p[0].is_finite() && p[1].is_finite() && p[0] != 0. {
            out[i + 1] = p[1] / p[0] - 1.;
        }
    }
    out
}

/// Average true range using Wilder's smoothing. The first true range is high − low.
pub fn atr(data: &[Candle], window: usize) -> Result<Vec<f64>> {
    crate::validate(data)?;
    let ranges: Vec<_> = data
        .iter()
        .enumerate()
        .map(|(i, c)| {
            if i == 0 {
                return c.high - c.low;
            }
            let prev = data[i - 1].close;
            c.high.max(prev) - c.low.min(prev)
        })
        .collect();
    smooth(&ranges, window, 1. / window as f64)
}

/// Cumulative volume-weighted typical price for one session.
pub fn vwap(data: &[Candle]) -> Result<Vec<f64>> {
    crate::validate(data)?;
    let (mut total, mut avg) = (0., 0.);
    data.iter()
        .map(|bar| {
            let v = bar
                .volume
                .ok_or_else(|| Error::invalid("VWAP needs volume for each bar"))?;
            total += v;
            if total == 0. {
                return Ok(f64::NAN);
            }
            avg += ((bar.high + bar.low + bar.close) / 3. - avg) * (v / total);
            Ok(avg)
        })
        .collect()
}
