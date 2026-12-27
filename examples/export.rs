//! Extended output formats. Install pdftops and FFmpeg for the last four files.
use rokivisual::prelude::*;
use std::f64::consts::TAU;

fn frame(i: usize) -> Chart {
    let t = i as f64 / 24. * TAU;
    curve(0.0..=TAU, |x| (x - t).sin())
        .title("Traveling wave")
        .y_range(-1.25..=1.25)
        .size(480, 270)
        .color("#006b8e")
}
fn main() -> rokivisual::Result<()> {
    let chart = frame(0);
    for extension in ["jpg", "tiff", "bmp", "webp", "ps", "eps"] {
        chart.save(format!("plot.{extension}"))?;
    }
    let movie = animation(24, frame).fps(24.);
    movie.save("travel.mp4")?;
    movie.save("travel.webm")?;
    Ok(())
}
