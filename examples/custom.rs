use rokivisual::prelude::*;
use std::f64::consts::TAU;

fn main() -> rokivisual::Result<()> {
    let theta: Vec<_> = (0..=360).map(|i| TAU * i as f64 / 360.).collect();
    let pattern = polar(&theta, theta.iter().map(|t| 0.6 + 0.4 * (t * 5.).cos()))
        .color("#096f7e")
        .title("Periodic response")
        .radius(1.);
    let score = radar(
        ["Speed", "Range", "Cost", "Accuracy", "Power"],
        [4, 3, 2, 5, 4],
    )
    .label("A")
    .radar([2, 4, 4, 3, 2])
    .label("B")
    .title("Profiles")
    .radius(5.)
    .rings(5);
    let shares = donut(["North", "South", "East", "West"], [47, 23, 18, 12])
        .precision(0)
        .center_text("100%")
        .title("Allocation");
    let chart = waterfall(
        ["Start", "Orders", "Cost", "Fees", "Bonus"],
        [125, 64, -51, -25, 38],
    )
    .value_labels(true)
    .title("Changes");
    let board = grid(2)
        .panel(pattern)
        .panel(score)
        .panel(shares)
        .panel(chart)
        .size(1000, 700);
    board.save("custom.svg")?;
    board.save("custom.html")?;
    #[cfg(feature = "png")]
    board.save("custom.png")?;
    Ok(())
}
