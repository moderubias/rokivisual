use rokivisual::prelude::*;
use std::f64::consts::TAU;

fn wave(i: usize) -> Chart {
    let phase = TAU * i as f64 / 36.;
    let c = chart()
        .sample(0.0..=TAU, 160, |x| (2. * x - phase).sin() * x.sin())
        .x_ticks([
            (0.0, "0"),
            (TAU / 4., "π/2"),
            (TAU / 2., "π"),
            (3. * TAU / 4., "3π/2"),
            (TAU, "2π"),
        ])
        .y_range(-1.25..=1.25)
        .title("Amplitude modulation")
        .theme(Theme::paper())
        .size(600, 320);
    #[cfg(feature = "math")]
    let c = c
        .x_math(r"\theta")
        .y_math(r"A(\theta,t)")
        .formula((TAU / 2., 1.02), r"\sin(2\theta-\omega t)\, \sin \theta")
        .color("#243547");
    c
}

fn main() -> rokivisual::Result<()> {
    let movie = animation(36, wave).fps(18.);
    movie.save("wave.html")?;
    wave(3).save("wave.svg")?;
    #[cfg(feature = "gif")]
    movie.save("wave.gif")?;
    #[cfg(feature = "png")]
    wave(3).save("wave.png")?;
    Ok(())
}
