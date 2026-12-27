use rokivisual_core::*;

#[test]
fn scales_are_invertible_and_respect_explicit_limits() -> Result<()> {
    for scale in [
        Scale::Linear,
        Scale::Ln,
        Scale::Log10,
        Scale::Log2,
        Scale::Sqrt,
        Scale::SymLog(1.0),
    ] {
        for reverse in [false, true] {
            let axis = Axis::new()
                .scale(scale)
                .range(0.1..=100.0)
                .inverted(reverse);
            let mapping = axis.mapping(Domain::empty())?;
            assert_eq!(mapping.fraction(0.1), f64::from(reverse));
            for i in 0..=100 {
                let v = 0.1 + i as f64 * 0.999;
                assert!((v - mapping.value(mapping.fraction(v))).abs() < 1e-10);
            }
        }
    }
    let signed = Axis::new()
        .scale(Scale::SymLog(0.01))
        .range(-10..=10)
        .mapping(Domain::empty())?;
    assert_eq!(signed.fraction(0.), 0.5);
    assert!((signed.fraction(-2.) + signed.fraction(2.) - 1.).abs() < 1e-12);
    Ok(())
}

#[test]
fn utc_ticks_follow_calendar_months() -> Result<()> {
    let a = date("2024-01-01")?;
    let b = date("2024-04-01")?;
    let axis = Axis::new().range(a..=b).format(Format::date("%m-%d"));
    let ticks = axis.locate(axis.mapping(Domain::empty())?, 4)?;
    assert_eq!(
        ticks.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>(),
        ["01-01", "02-01", "03-01", "04-01"]
    );
    assert!((ticks[2].0 - ticks[1].0 - 29. / 91.).abs() < 1e-12);
    assert!(date("2023-02-29").is_err());
    assert!(Format::date("%").format(0., 1.).is_err());
    Ok(())
}

#[test]
fn reject_invalid_domains_and_control_tick_density() {
    let data = Domain::new(0., 10.);
    assert!(Axis::new().scale(Scale::Log10).mapping(data).is_err());
    assert!(Axis::new().scale(Scale::SymLog(-1.)).mapping(data).is_err());
    assert!(Axis::new().range(1..=1).mapping(data).is_err());
    let crowded = Axis::new().tick_step(1e-10);
    assert!(crowded.locate(crowded.mapping(data).unwrap(), 5).is_err());
    assert!(Format::Fixed(1000).format(0., 1.).is_err());
}

#[test]
fn close_numbers_and_custom_formats() -> Result<()> {
    let axis = Axis::new().range(1e12..=1e12 + 1.);
    let ticks = axis.locate(axis.mapping(Domain::empty())?, 4)?;
    assert_eq!(ticks.len(), 5);
    assert!(ticks.windows(2).all(|ab| ab[0].1 != ab[1].1));
    assert_eq!(Format::Percent(2).format(-0.2, 0.1)?, "-20.00%");
    assert_eq!(Format::Si.format(2.5e6, 100.)?, "2.5M");
    Ok(())
}

#[test]
fn utc_datetimes_on_both_sides_of_unix_epoch() -> Result<()> {
    let t: Timestamp = "1969-12-31T23:59:59.250Z".parse().unwrap();
    assert_eq!(t.to_f64(), -0.75);
    assert_eq!(
        Format::date("%Y-%m-%d %H:%M:%S").format(t.to_f64(), 1.)?,
        "1969-12-31 23:59:59"
    );
    assert_eq!(date("1970-01-01")?.to_f64(), 0.);
    assert_eq!(date("1970-01-01")?.at(1, 0, 0, 0).to_f64(), 3600.);
    assert!(date("2026-02-29").is_err());
    Ok(())
}
