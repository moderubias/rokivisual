# rokivisual-render

Output backends for [Rokivisual](https://github.com/moderubias/rokivisual). SVG and standalone interactive HTML are available without enabling any features. All graphics and scripts in the exported HTML are local.

```rust
use rokivisual_core::{Backend, Canvas, Paint, Scene};
use rokivisual_render::Svg;

let mut canvas = Canvas::default();
canvas.circle((50., 50.), 15., Paint::fill("#08796b"));
let scene = Scene {
    width: 100, height: 100, canvas,
    title: "Disk".into(), description: "A teal disk".into(),
};
assert!(Svg.render(&scene)?.contains("<circle"));
# Ok::<(), rokivisual_core::Error>(())
```

Optional features include `png`, `pdf`, `images` for embedded rasters, `math` for LaTeX formulas and `gif` for animated exports. PNG and PDF use system fonts. The RGBA image buffers use straight alpha. The `raster` feature adds JPEG, TIFF, BMP and WebP encoding. The optional `postscript` and `video` features invoke local pdftops and FFmpeg when those specific formats are requested.

Kiyoshima Open · MIT OR Apache-2.0
