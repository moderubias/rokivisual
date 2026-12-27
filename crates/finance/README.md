# rokivisual-finance

OHLCV chart layers and numerical indicators for [Rokivisual](https://github.com/moderubias/rokivisual).

```rust
use rokivisual_finance::{Candle, sma, validate};

let data = [Candle::new(1, 10., 12., 9., 11.).volume(5.)];
validate(&data)?;
let average = sma(&[2., 4., 6.], 2)?;
assert!(average[0].is_nan());
assert_eq!(&average[1..], &[3., 5.]);
# Ok::<(), rokivisual_core::Error>(())
```

Timestamps must be finite and strictly increasing. The indicators retain input alignment and mark warm-up periods with NaN. VWAP accumulates over one supplied session.

Kiyoshima Open · MIT OR Apache-2.0
