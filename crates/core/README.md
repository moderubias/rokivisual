# rokivisual-core

Shared types for [Rokivisual](https://github.com/moderubias/rokivisual) and independent extensions.

Use `Canvas` to build a typed scene in logical pixels and `Backend` to consume it.
A `Draw` implementation can participate in inherited themes and shared panel layouts.
`Axis` separates limits, transforms, tick placement and formatting.

```rust
use rokivisual_core::{Axis, Domain, Scale};

let axis = Axis::new().scale(Scale::Log10).range(1..=100);
let mapping = axis.mapping(Domain::empty())?;
assert_eq!(mapping.fraction(10.), 0.5);
assert_eq!(mapping.value(0.5), 10.);
# Ok::<(), rokivisual_core::Error>(())
```

The `kernix` and `nodix` features opt into adapter types. Neither is required to implement a renderer.

Kiyoshima Open · MIT OR Apache-2.0
