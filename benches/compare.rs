//! Binary protocol for ci/compare.py. Decode before timing and retain one sample for validation.
use rokivisual::prelude::*;
use std::io::{Read, Write};
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 4 {
        eprintln!("Use just compare to run the cross-library benchmark");
        return Ok(());
    }
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input)?;
    let (pairs, remainder) = input.as_chunks::<16>();
    if !remainder.is_empty() || pairs.is_empty() {
        return Err("expected little-endian pairs".into());
    }
    let (x, y): (Vec<_>, Vec<_>) = pairs
        .iter()
        .map(|p| {
            (
                f64::from_le_bytes(p[..8].try_into().unwrap()),
                f64::from_le_bytes(p[8..].try_into().unwrap()),
            )
        })
        .unzip();
    let repeats: usize = args[2].parse()?;
    for i in 0..=repeats {
        let start = Instant::now();
        let chart = match args[0].as_str() {
            "line" => line(&x, &y).width(2.),
            "scatter" => scatter(&x, &y).marker_size(2.).marker_edge(Color::None, 0.),
            _ => return Err("unsupported mark".into()),
        }
        .color("#1561c1")
        .x_range(0..=50)
        .y_range(-2..=2)
        .grid_lines(GridLines::None)
        .size(1200, 480);
        let chart = if args[3] == "full" {
            chart.simplify(0.)
        } else {
            chart
        };
        let bytes = match args[1].as_str() {
            "svg" => chart.svg()?.into_bytes(),
            "png" => chart.png()?,
            _ => return Err("unsupported format".into()),
        };
        let duration = start.elapsed();
        if i == 0 {
            std::io::stdout().write_all(&bytes)?;
        } else {
            eprintln!("{}", duration.as_nanos());
        }
    }
    Ok(())
}
