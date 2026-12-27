//! Distribution, paired data and repeated observations in a single figure.
use rokivisual::prelude::*;
fn main() -> rokivisual::Result<()> {
    let samples: Vec<_> = (0..180)
        .map(|i| {
            let t = i as f64;
            (t * 3.1 + 0.2).sin() + (t * 7.31).cos() + (t * 2.7).sin() * 0.54
        })
        .collect();
    let x: Vec<_> = samples
        .iter()
        .enumerate()
        .map(|(i, v)| i as f64 * 0.02 + 0.5 * v)
        .collect();
    let y: Vec<_> = x.iter().zip(&samples).map(|(x, v)| 0.8 * x + v).collect();
    let groups = [("I", &samples), ("II", &x), ("III", &y)];
    let density = histogram(&samples, Hist::new(18).stat(Stat::Density))
        .opacity(0.35)
        .label("Density")
        .kde(&samples)
        .label("Gaussian KDE")
        .rug(&samples)
        .title("Distribution");
    let fit = regplot(&x, &y)
        .title("Linear regression")
        .subtitle("95% pointwise bootstrap interval");
    let repeats = (0..300).map(|i| {
        let t = (i % 15) as f64;
        let group = if i < 150 { "Control" } else { "Treatment" };
        let mean = if i < 150 { 0.4 * t } else { 0.65 * t };
        (group, t, mean + samples[i % 180] * 1.8)
    });
    let estimates = records(repeats)
        .x(|row| row.1)
        .y(|row| row.2)
        .hue(|row| row.0)
        .estimate(Estimator::Mean, Interval::StdError)
        .title("Mean ± standard error");
    let figure = grid(2)
        .panel(density)
        .panel(fit)
        .panel(violinplot(groups).title("Sample distributions"))
        .panel(estimates)
        .size(1060, 730)
        .theme(Theme::paper());
    figure.save("statistics.svg")?;
    figure.save("statistics.html")?;
    #[cfg(feature = "png")]
    figure.save("statistics.png")?;
    Ok(())
}
