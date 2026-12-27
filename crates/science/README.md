# rokivisual-science

Fields, triangulation, streamlines and vector-based spatial plots for [Rokivisual](https://github.com/moderubias/rokivisual).

```rust
use rokivisual_science::Field;

let z = Field::sample(-1.0..=1., -1.0..=1., (21, 21), |x,y| x+y)?;
assert_eq!(z.interpolate(0., 0.), Some(0.));
let levels = z.mesh().isolines([0.25, 0.75])?;
assert_eq!(levels.len(), 2);
# Ok::<(), rokivisual_core::Error>(())
```

Field shape is (nx, ny) with x varying fastest. Kernix input uses logical `[row, column]` indices. Explicit meshes or Delaunay triangulation can be used for scattered samples. Orthographic 3D rendering uses mean-depth ordering.

Kiyoshima Open · MIT OR Apache-2.0
