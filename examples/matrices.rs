use rokivisual::{
    kernix::{Kahen, Order, Tensor, matrix},
    prelude::*,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let matrix = matrix![0.9,0.3,1.0,0.4,0.8;
        0.1,0.8,0.3,1.0,0.2;
        0.85,0.12,0.9,0.35,1.0;
        0.22,0.92,0.4,0.94,0.1;
        0.75,0.34,0.8,0.3,0.87]?;
    let data: Vec<_> = (0..240 * 240)
        .map(|i| {
            let x = (i % 240) as f64 / 30. - 4.;
            let y = (i / 240) as f64 / 30. - 4.;
            ((x * x + y * y) * 1.6).cos() * (-0.15 * (x * x + y * y)).exp()
        })
        .collect();
    let t = Tensor::from_vec(data, Kahen::new([240, 240])?, Order::C)?;
    let c = grid(2)
        .panel(
            clustermap(&matrix)
                .title("Average linkage")
                .x_labels(["A", "B", "C", "D", "E"])
                .y_labels(["S1", "S2", "S3", "S4", "S5"])
                .value_format(Format::Fixed(2))
                .square(true),
        )
        .panel(
            imshow(&t)
                .title("Scalar field  ·  240 × 240")
                .smooth(true)
                .value_range(-1., 1.)
                .colormap(Palette::diverging())
                .colorbar(true),
        )
        .size(1000, 460);
    c.save("matrices.svg")?;
    c.save("matrices.html")?;
    #[cfg(feature = "png")]
    c.save("matrices.png")?;
    #[cfg(feature = "pdf")]
    c.save("matrices.pdf")?;
    Ok(())
}
