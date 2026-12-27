//! No data frame or schema declaration is required.
use rokivisual::prelude::*;

struct Trial {
    device: &'static str,
    model: &'static str,
    power: f64,
    throughput: f64,
}

fn main() -> rokivisual::Result<()> {
    let mut trials = Vec::new();
    for (i, device) in ["CPU", "GPU", "NPU"].into_iter().enumerate() {
        for (j, model) in ["Small", "Large"].into_iter().enumerate() {
            for n in 1..=35 {
                let t = n as f64;
                let rate = 3. + i as f64 - j as f64 * 1.6;
                trials.push(Trial {
                    device,
                    model,
                    power: t,
                    throughput: 20. + rate * t + 15. * (t * 7.4 + rate).sin(),
                });
            }
        }
    }
    let chart = records(&trials)
        .x(|r| r.power)
        .x_label("Power, W")
        .y(|r| r.throughput)
        .y_label("Samples / s")
        .hue(|r| r.model)
        .facet(3, |r| r.device)
        .regression(Some(Bootstrap::default()))
        .share_x()
        .share_y()
        .size(1150, 480)
        .palette(Palette::colorblind())
        .title("Throughput vs power")
        .subtitle("Simulated measurements · 95% pairs bootstrap");
    chart.save("facets.svg")?;
    chart.save("facets.html")?;
    #[cfg(feature = "png")]
    chart.save("facets.png")?;
    Ok(())
}
