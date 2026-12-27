use rokivisual_finance::*;

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-8, "{actual} vs {expected}");
}

#[test]
fn indicators_preserve_alignment_and_restart_after_gaps() {
    let v = [1., 2., 3., 7., f64::NAN, 2., 4., 6.];
    let a = sma(&v, 3).unwrap();
    assert_eq!(a.len(), v.len());
    for i in [0, 1, 4, 5, 6] {
        assert!(a[i].is_nan());
    }
    assert_eq!([a[2], a[3], a[7]], [2., 4., 4.]);
    let e = ema(&v, 3).unwrap();
    assert_eq!([e[2], e[3], e[7]], [2., 4.5, 4.]);
    assert!(sma(&v, 0).is_err());
    let b = bollinger(&[1e9, 1e9 + 2., 1e9 + 4.], 2, 2.).unwrap();
    assert_eq!(b.upper[2], 1e9 + 5.);
    assert_eq!(b.lower[2], 1e9 + 1.);
    assert!(bollinger(&v, 3, -1.).is_err());
}

#[test]
fn momentum_and_drawdown_examples() {
    let v = [1., 2., 3., 4., 5., 6., 7., 8.];
    assert_eq!(rsi(&v, 3).unwrap()[3], 100.);
    assert_eq!(rsi(&[1.; 5], 2).unwrap()[4], 50.);
    close(rsi(&[1., 3., 2.], 2).unwrap()[2], 200. / 3.);
    let m = macd(&v, 2, 4, 2).unwrap();
    close(m.line[3], 1.);
    assert!(m.signal[3].is_nan());
    close(m.signal[4], 1.);
    close(m.histogram[4], 0.);
    assert!(macd(&v, 4, 2, 2).is_err());
    close(drawdown(&[50., 100., 70.]).unwrap()[2], -0.3);
    close(returns(&[50., 75.])[1], 0.5);
    assert!(drawdown(&[0.]).is_err());
}

#[test]
fn true_range_and_volume_weighting() {
    let data = [
        Candle::new(0, 10., 11., 9., 10.).volume(1.),
        Candle::new(1, 13., 14., 12., 13.).volume(3.),
    ];
    close(atr(&data, 2).unwrap()[1], 3.);
    close(vwap(&data).unwrap()[1], 12.25);
    assert!(validate(&[data[1], data[0]]).is_err());
    assert!(validate(&[Candle::new(0, 9., 12., 10., 11.)]).is_err());
    assert!(validate(&[data[0].volume(-1.)]).is_err());
    assert!(validate(&[data[0], data[0]]).is_err());
}
