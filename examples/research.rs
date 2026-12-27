//! A custom overlay, two y axes, logarithmic x and explicit limits.
use rokivisual::prelude::*;

fn main() -> rokivisual::Result<()> {
    let values = [1., 2., 4., 8., 16., 32., 64., 128.];
    let throughput = [115., 187., 356., 600., 763., 835., 840., 821.];
    let spread = [11., 20., 30., 18., 24., 16., 21., 13.];
    let energy = [1.0, 1.3, 1.6, 2.1, 2.6, 3.8, 5.6, 8.0];
    let chart = line(values, throughput)
        .label("Throughput")
        .errorbar(values, throughput, spread)
        .link_previous()
        .width(1.6)
        .line(values, energy)
        .label("Power")
        .secondary_y()
        .color("#bb521d")
        .dash(Dash::Dashed)
        .marker(Marker::Diamond)
        .x_axis(
            Axis::new()
                .scale(Scale::Log2)
                .label("Batch size")
                .minor_ticks(1),
        )
        .y_label("Samples / s")
        .y_range(0..=1000)
        .right_axis(Axis::new().range(0..=10).label("Power, W").color("#bb521d"))
        .vspan(16..=32)
        .color("#457cb5")
        .opacity(0.1)
        .annotation(
            Annotation::new((32., 835.), "Operating point")
                .offset(-68., -31.)
                .arrow(true),
        )
        .color("#334155")
        .custom(Bounds::empty(), |area| {
            let p = area.project((32., 835.));
            area.canvas.circle(p, 11., Paint::stroke("#334155", 1.3));
            Ok(())
        })
        .theme(Theme::paper())
        .grid_lines(GridLines::Y)
        .size(860, 466)
        .title("Batch-size sweep")
        .subtitle("Throughput and power consumption")
        .caption("Illustrative data   ·   Error bars show the supplied symmetric intervals.")
        .description("Throughput levels off around 32 samples as power consumption increases.");
    chart.save("research.html")?;
    chart.save("research.svg")?;
    #[cfg(feature = "pdf")]
    chart.save("research.pdf")?;
    #[cfg(feature = "png")]
    chart.save("research.png")?;
    Ok(())
}
