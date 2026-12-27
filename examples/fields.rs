use rokivisual::prelude::*;

fn main() -> rokivisual::Result<()> {
    let z = Field::sample(-3.0..=3., -3.0..=3., (45, 45), |x, y| {
        (2. * x).sin() * (1.5 * y).cos() * (-0.2 * (x * x + y * y)).exp()
    })?;
    let flow = VectorField::sample(-1.0..=1., -1.0..=1., (21, 21), |x, y| {
        (-y + 0.12 * x, x + 0.12 * y)
    })?;
    let contours = filled_contours(&z, 12, Palette::diverging())
        .contour(&z, 12)
        .color("#42516c")
        .opacity(0.65)
        .width(0.65)
        .title("Contours")
        .x_label("x")
        .y_label("y");
    let field = cells(&flow.magnitude(), Palette::magma())
        .streamplot(&flow, 15)
        .color("#f8f6f7")
        .opacity(0.85)
        .width(1.3)
        .title("Flow and speed");
    let shape = surface(&z)
        .view(32., 29.)
        .colormap(Palette::diverging())
        .axis_labels("x", "y", "z")
        .title("Surface");
    let helix = plot3d((0..400).map(|i| {
        let t = i as f64 / 20.;
        (t.cos(), t.sin(), t * 0.1)
    }))
    .colormap(Palette::viridis())
    .width(3.)
    .view(30., 18.)
    .axis_labels("x", "y", "t")
    .title("Trajectory");
    let figure = grid(2)
        .panel(contours)
        .panel(field)
        .panel(shape)
        .panel(helix)
        .size(1080, 792);
    figure.save("fields.svg")?;
    figure.save("fields.html")?;
    #[cfg(feature = "png")]
    figure.save("fields.png")?;
    Ok(())
}
