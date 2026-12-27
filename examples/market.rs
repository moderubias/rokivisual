//! Reproducible, synthetic daily OHLCV data. No data downloads.
use rokivisual::{Number, prelude::*};

fn main() -> rokivisual::Result<()> {
    let start = date("2026-01-05")?.to_f64();
    let mut last = 102.;
    let candles: Vec<_> = (0..84)
        .map(|i| {
            let day = i + 2 * (i / 5);
            let x = i as f64;
            let open = last + 0.9 * (x * 3.1 + 0.8).cos();
            let close = 102.
                + 0.19 * x
                + 4.3 * (x * 0.19).sin()
                + 1.6 * (x * 0.73).sin()
                + 0.95 * (x * 2.7).cos();
            last = close;
            Candle::new(
                start + day as f64 * 86400.,
                open,
                open.max(close) + 0.87,
                open.min(close) - 1.12,
                close,
            )
            .volume(18000. + 14500. * (open - close).abs() + 12000. * (x * 0.85).cos())
        })
        .collect();
    let figure = market(candles)
        .x_axis(Axis::new().format(Format::date("%d %b")).padding(0.01))
        .price_axis(Axis::new().format(Format::currency("$", 0)))
        .compact(true)
        .bollinger(16, 2.)
        .ema(8)
        .volume()
        .rsi(14)
        .macd(12, 26, 9)
        .build()
        .theme(Theme::dark())
        .title("Northbay   /   Daily price and momentum")
        .subtitle("Synthetic series    ·    84 sessions    ·    USD")
        .size(1080, 920);
    figure.save("market.svg")?;
    figure.save("market.html")?;
    #[cfg(feature = "png")]
    figure.save("market.png")?;
    #[cfg(feature = "pdf")]
    figure.save("market.pdf")?;
    Ok(())
}
