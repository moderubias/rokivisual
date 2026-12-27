//! Run with: cargo run --release --no-default-features --example large_series
//! Measures data preparation and SVG serialization separately, with no disk I/O.
use rokivisual::prelude::*;
use std::time::Instant;

fn main() -> rokivisual::Result<()> {
    let start = Instant::now();
    let points = 1_000_000;
    let series = plot((0..points).map(|i| {
        let x = i as f64 / 5000.;
        let y = if i == 500_001 {
            2.
        } else {
            x.sin() + 0.1 * (40. * x).sin()
        };
        (i, y)
    }))
    .size(1200, 480);
    println!("Build {points} points: {:?}", start.elapsed());
    for (name, chart) in [
        ("All", series.clone().simplify(0.)),
        ("Default", series.clone()),
        ("LTTB", series.clone().downsample(2400)),
        ("Window", series.x_range(499_500..=500_500)),
    ] {
        let start = Instant::now();
        let svg = chart.svg()?;
        println!(
            "{name}: {} bytes, {} vertices, {:?}",
            svg.len(),
            svg.split_once("data-series=")
                .unwrap()
                .1
                .matches('L')
                .count()
                + 1,
            start.elapsed()
        );
    }
    Ok(())
}
