<p align="center">
  <img src="https://raw.githubusercontent.com/moderubias/rokivisual/main/docs/assets/rokivisual.svg" alt="Rokivisual — Data visualization for Rust" width="100%">
</p>

<p align="center">
  <a href="https://crates.io/crates/rokivisual"><img alt="crates.io" src="https://img.shields.io/crates/v/rokivisual?color=087f76&amp;label=crates.io"></a>
  <a href="https://docs.rs/rokivisual"><img alt="API documentation" src="https://docs.rs/rokivisual/badge.svg"></a>
  <a href="https://github.com/moderubias/rokivisual/actions/workflows/ci.yml"><img alt="Rust CI" src="https://github.com/moderubias/rokivisual/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/moderubias/rokivisual/blob/main/Cargo.toml"><img alt="Rust edition 2024" src="https://img.shields.io/badge/Rust-2024-345269"></a>
  <a href="https://github.com/moderubias/rokivisual/blob/main/docs/README-LICENSING.md"><img alt="Kiyoshima Open License profile" src="https://img.shields.io/badge/Kiyoshima-Open%20License-087f76"></a>
  <a href="https://github.com/moderubias/rokivisual/blob/main/LICENSE"><img alt="MIT or Apache 2.0" src="https://img.shields.io/badge/SPDX-MIT%20or%20Apache--2.0-345269"></a>
</p>

<p align="center">
  <a href="https://docs.rs/rokivisual"><strong>API reference</strong></a> ·
  <a href="https://github.com/moderubias/rokivisual/releases/latest/download/rokivisual-gallery.html">Offline gallery</a> ·
  <a href="https://github.com/moderubias/rokivisual/tree/main/examples">Examples</a> ·
  <a href="https://github.com/moderubias/rokivisual/blob/main/docs/benchmarks.md">Benchmarks</a> ·
  <a href="https://github.com/moderubias/rokivisual/releases/latest">Latest release</a> ·
  <a href="https://github.com/moderubias/rokivisual/blob/main/docs/README.ru.md">Русский</a>
</p>

**Rokivisual** turns Rust arrays, iterators, [Kernix tensors](https://github.com/moderubias/kernix) and [Nodix graphs](https://github.com/moderubias/nodix) into figures. Layer observations over a model, compare groups across panels, or draw your own geometry. Each figure owns its data and can render to multiple formats.

```sh
cargo add rokivisual
```

## Plot a signal

Start with `plot([3, 1, 4, 1, 5]).show()?` for a quick look. To compare measurements with a model, give each series a label and save the figure.

```rust,no_run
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
```

[![Damped oscillation with six observations over a fitted curve](https://raw.githubusercontent.com/moderubias/rokivisual/main/docs/assets/signal.svg)](https://github.com/moderubias/rokivisual/blob/main/examples/signal.rs)

Use `.explore()?` to pan, zoom, toggle series and measure intervals in a browser. On a server, `.svg()?`, `.html()?`, `.png()?` and `.pdf()?` return the result in memory.

## Choose a chart

| [Statistical distributions](https://github.com/moderubias/rokivisual/blob/main/examples/statistics.rs) | [Financial time series](https://github.com/moderubias/rokivisual/blob/main/examples/market.rs) |
| --- | --- |
| [![Density, regression, violin plots and standard errors](https://raw.githubusercontent.com/moderubias/rokivisual/main/docs/assets/statistics.png)](https://github.com/moderubias/rokivisual/blob/main/examples/statistics.rs) | [![Candlesticks, volume, RSI and MACD for synthetic data](https://raw.githubusercontent.com/moderubias/rokivisual/main/docs/assets/market.png)](https://github.com/moderubias/rokivisual/blob/main/examples/market.rs) |
| **[Fields and surfaces](https://github.com/moderubias/rokivisual/blob/main/examples/fields.rs)** | **[Polar and categorical charts](https://github.com/moderubias/rokivisual/blob/main/examples/custom.rs)** |
| [![Contours, streamlines, a surface and a 3D trajectory](https://raw.githubusercontent.com/moderubias/rokivisual/main/docs/assets/fields.png)](https://github.com/moderubias/rokivisual/blob/main/examples/fields.rs) | [![Polar curves, radar, donut and waterfall charts](https://raw.githubusercontent.com/moderubias/rokivisual/main/docs/assets/custom.png)](https://github.com/moderubias/rokivisual/blob/main/examples/custom.rs) |

[Download the offline gallery](https://github.com/moderubias/rokivisual/releases/latest/download/rokivisual-gallery.html) and open it in a browser. All ten figures, their controls and the corresponding Rust examples are in one HTML file.

## Compose a figure

`.label()`, `.color()` and `.marker()` apply to the last layer. A theme on a grid flows down to its panels. Use `.share_x()` or `.share_y()` to align the axes across panels.

```rust
use rokivisual::{kernix::matrix, nodix::prelude::Graph, prelude::*};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a = matrix![1.0, 0.3; 0.3, 1.0]?;
    let graph = Graph::from_edges(3, [(0, 1), (1, 2)])?;

    let figure = grid(2)
        .panel(heatmap(&a).title("Correlation").square(true))
        .panel(network(&graph).title("Connectivity"))
        .theme(Theme::dark())
        .size(960, 400);

    let svg = figure.svg()?;
    assert!(svg.contains("Connectivity"));
    Ok(())
}
```

| Task | Start with | Example |
| --- | --- | --- |
| Compare measurements and uncertainty | `errorbar`, `fill_between`, `secondary_y` | [Two axes and a custom overlay](https://github.com/moderubias/rokivisual/blob/main/examples/research.rs) |
| Split records into panels | `records`, `hue`, `facet`, `regression` | [Grouped observations](https://github.com/moderubias/rokivisual/blob/main/examples/facets.rs) |
| Inspect paired samples | `kde2d`, `hexbin`, `jointplot`, `residplot` | [Relationships](https://github.com/moderubias/rokivisual/blob/main/examples/relationships.rs) |
| Explore matrices | `plot_columns`, `clustermap`, `imshow` | [Kernix tensors](https://github.com/moderubias/rokivisual/blob/main/examples/matrices.rs) |
| Animate a function | `animation`, `fps`, `save` | [Wave with math labels](https://github.com/moderubias/rokivisual/blob/main/examples/wave.rs) |

For a custom layer, supply bounds and a drawing function to `chart().custom(…)`. Implement `Draw` for a new panel type or `Backend` to consume the typed scene in your own application.

## Choose a build

The default features are `stats`, `finance`, `science`, `images`, `png` and `pdf`. For SVG, standalone HTML, Kernix and Nodix alone, use the smaller build.

```toml
[dependencies]
rokivisual = { version = "0.1.0", default-features = false }
```

| Optional feature | Output | Additional requirements |
| --- | --- | --- |
| `math` | LaTeX math as vector outlines | Rust 1.99 or newer |
| `gif` | Animated GIF | Rust encoder |
| `raster` | JPEG, TIFF, BMP, WebP | Rust encoders |
| `postscript` | PS, EPS | Local `pdftops` |
| `video` | MP4, WebM | Local FFmpeg with libx264 or libvpx-vp9 |

For printing, `.inches(4., 3.).dpi(300.)` produces a 1200 × 900 PNG. PNG and PDF use system fonts. The built-in themes request DejaVu Sans or DejaVu Serif.

## Performance

A 100,000-point line took **4.5–5.1 ms** to construct and export as SVG in two local runs. Each run reports the median of seven warm measurements on an Intel Core i3-1215U. See the [methodology and raw results](https://github.com/moderubias/rokivisual/blob/main/docs/benchmarks.md) for the corresponding Matplotlib and Seaborn measurements.

Dense lines use a geometric tolerance of 0.1 logical pixels. Use `.simplify(0.)` to keep every visible vertex or `.downsample(n)` to set a point budget per uninterrupted segment.

## Development

```sh
cargo run --example signal
cargo run --example market
cargo run --all-features --example wave
just ci
```

[Workspace guide](https://github.com/moderubias/rokivisual/blob/main/docs/workspace.md) · [Recipes](https://github.com/moderubias/rokivisual/blob/main/docs/guide.md) · [Feature coverage and limitations](https://github.com/moderubias/rokivisual/blob/main/docs/coverage.md)

## License

Rokivisual uses the **[Kiyoshima Open License](https://github.com/moderubias/rokivisual/blob/main/docs/README-LICENSING.md)** profile. Choose the [MIT License](https://github.com/moderubias/rokivisual/blob/main/LICENSES/MIT.txt) or the [Apache License 2.0](https://github.com/moderubias/rokivisual/blob/main/LICENSES/Apache-2.0.txt).

The [license passport](https://github.com/moderubias/rokivisual/blob/main/KIYOSHIMA.json) records the SPDX expression `MIT OR Apache-2.0` for tooling. The [licensing notice](https://github.com/moderubias/rokivisual/blob/main/LICENSE) and the two license texts govern the software.

Copyright © 2026 Akayo Kiyoshima.
