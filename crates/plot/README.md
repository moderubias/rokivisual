# rokivisual-plot

Data-space layers, shared axes and radial charts for [Rokivisual](https://github.com/moderubias/rokivisual).

A layer contributes data limits, style and a drawing function. Use `PlotArea` for coordinate transforms inside the final viewport. For a complete application, the `rokivisual` facade supplies the builders and output methods.

```rust
use rokivisual_plot::{Bounds, Layer};

let layer = Layer::new(Bounds::new((0., 1.), (0., 1.)), |area| {
    area.line((0., 0.), (1., 1.), area.style.stroke());
    Ok(())
}).label("Identity");
assert_eq!(layer.style.label, "Identity");
```

Kiyoshima Open · MIT OR Apache-2.0
