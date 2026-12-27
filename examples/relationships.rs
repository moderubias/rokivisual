use rokivisual::prelude::*;

fn main() -> rokivisual::Result<()> {
    let points = (1..=420).map(|i| {
        let t = i as f64;
        let x = (0.7 * t).sin() + (t * 0.38).cos() + 0.15 * (t * 2.37).sin();
        (x, 0.65 * x + 0.38 * (t * 2.).cos() + 0.5 * (t * 1.1).sin())
    });
    let (x, y): (Vec<_>, Vec<_>) = points.unzip();
    let figure = grid(2)
        .panel(
            kde2d(&x, &y)
                .hide_colorbar()
                .title("Kernel density")
                .subtitle("Contours enclosing 50%, 80% and 95% of grid mass"),
        )
        .panel(hexbin(&x, &y, 20).title("Hexagonal bins"))
        .panel(jointplot(&x, &y).title("Marginal densities"))
        .panel(
            residplot(&x, &y, 1)
                .marker_size(2.5)
                .opacity(0.7)
                .title("Residuals"),
        )
        .size(1152, 1080);
    figure.save("relationships.svg")?;
    figure.save("relationships.html")?;
    #[cfg(feature = "png")]
    figure.save("relationships.png")?;
    Ok(())
}
