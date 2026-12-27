use rokivisual::prelude::*;

fn main() -> rokivisual::Result<()> {
    curve(0.0..=10.0, |t| (2.0 * t).sin() * (-0.2 * t).exp())
        .label("Model")
        .scatter(
            [0.6, 2.2, 4.0, 5.3, 7.2, 8.6],
            [0.8, -0.65, 0.39, -0.25, 0.25, -0.19],
        )
        .label("Samples")
        .title("Damped oscillation")
        .x_label("Time (s)")
        .palette(Palette::new(["#087f76", "#d05b28"]))
        .size(880, 340)
        .save("signal.svg")
}
