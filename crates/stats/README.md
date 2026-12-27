# rokivisual-stats

Distribution and statistical layers for [Rokivisual](https://github.com/moderubias/rokivisual).
Compute estimates without a renderer or pass the resulting layers to numeric axes.

```rust
use rokivisual_stats::{Hist, Stat, polyfit};

let bins = Hist::new([0., 1., 3.]).stat(Stat::Density).compute(&[0., 1., 2., 3.])?;
assert_eq!(bins.heights, [0.25, 0.375]);
let fit = polyfit(&[(1., 2.), (2., 4.), (3., 6.)], 1)?;
assert!((fit.predict(5.) - 10.).abs() < 1e-10);
# Ok::<(), rokivisual_core::Error>(())
```

Polynomial fits use a centered and scaled design and Kernix QR. The product Gaussian KDE uses chunked Kernix matrix products. Bootstrap estimates accept a reproducible seed.

Kiyoshima Open · MIT OR Apache-2.0
