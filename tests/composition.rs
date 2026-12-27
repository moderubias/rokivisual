use rokivisual::{Backend, Canvas, Draw, Result, Scene, Shared, layers::downsample, prelude::*};

#[test]
fn secondary_axes_and_reference_layers_keep_distinct_scales() -> Result<()> {
    let c = plot([1, 2, 3])
        .label("small")
        .plot([200, 300, 400])
        .label("large")
        .secondary_y()
        .right_axis(Axis::new().label("EUR").format(Format::currency("€", 0)))
        .x_range(0..=2)
        .vline(100)
        .hspan(-20..=0);
    assert_eq!(c.bounds()?.y, Some((1., 3.)));
    assert_eq!(c.bounds()?.x, Some((0., 2.)));
    let svg = c.svg()?;
    assert!(svg.contains("€300"));
    assert!(svg.contains("EUR"));
    assert!(svg.contains("stroke-dasharray="));
    Ok(())
}

#[test]
fn custom_layers_and_backends_receive_the_final_coordinate_system() -> Result<()> {
    struct Inspector;
    impl Backend for Inspector {
        type Output = (u32, u32);
        fn render(&self, scene: &Scene) -> Result<Self::Output> {
            assert!(!scene.canvas.0.is_empty());
            Ok((scene.width, scene.height))
        }
    }
    let chart = chart()
        .custom(Bounds::new((1., 10.), (0., 2.)), |area| {
            let p = (2., 1.);
            let q = area.unproject(area.project(p));
            assert!((q.0 - p.0).abs() < 1e-10);
            area.circle(p, 4., area.style.patch());
            Ok(())
        })
        .x_scale(Scale::Log10)
        .color("#567")
        .size(450, 300);
    assert_eq!(chart.render(Inspector)?, (450, 300));
    assert!(chart.svg()?.contains("fill=\"#556677\""));
    Ok(())
}

#[test]
fn user_drawings_and_nested_grids_inherit_the_grid_theme() -> Result<()> {
    struct Custom;
    impl Draw for Custom {
        fn draw(&self, c: &mut Canvas, r: Rect, t: &Theme, _: Shared) -> Result<()> {
            assert_eq!(t.ink, Theme::dark().ink);
            c.circle(r.center(), 15., Paint::fill(t.ink));
            Ok(())
        }
    }
    let c = grid(2)
        .panel(Chart::new(Custom))
        .panel(grid(1).panel(plot([0, 2])))
        .theme(Theme::dark())
        .widths([1., 2.])
        .gap(12.);
    assert!(c.svg()?.contains("#f2f6ff"));
    assert!(grid(1).panel(plot([1])).widths([1., 2.]).svg().is_err());
    Ok(())
}

#[test]
fn gap_aware_sampling_and_style_validation() -> Result<()> {
    let mut p: Vec<_> = (0..1000).map(|i| (i as f64, 1.)).collect();
    p[315].1 = 100.;
    let res = downsample(&p, 30)?;
    assert_eq!(res.len(), 30);
    assert_eq!(res[0], p[0]);
    assert!(res.contains(&p[315]));
    assert_eq!(res[29], p[999]);
    p[400].1 = f64::NAN;
    let chart = plot(p);
    let sampled = chart.clone().downsample(20);
    assert_eq!(sampled.bounds()?.y, chart.bounds()?.y);
    assert!(sampled.svg()?.len() < chart.svg()?.len() / 3);
    assert!(plot([1]).opacity(2.).svg().is_err());
    assert!(plot([1]).width(-1.).svg().is_err());
    assert!(chart.downsample(2).svg().is_err());
    Ok(())
}

#[test]
fn clipping_sorted_lines_happens_before_decimation_preserving_crossings() -> Result<()> {
    let base = plot((0..10_000).map(|i| (i, if i == 5001 { 10 } else { 0 }))).x_range(4999..=5004);
    let doc = base.svg()?;
    let svg = roxmltree::Document::parse(&doc).unwrap();
    let line = svg
        .descendants()
        .find(|e| e.has_attribute("data-series"))
        .unwrap()
        .children()
        .find(|e| e.has_tag_name("path"))
        .unwrap();
    assert_eq!(line.attribute("d").unwrap().matches('L').count(), 7);
    let sampled = base.downsample(4).svg()?;
    let svg = roxmltree::Document::parse(&sampled).unwrap();
    let line = svg
        .descendants()
        .find(|e| e.has_attribute("data-series"))
        .unwrap()
        .children()
        .find(|e| e.has_tag_name("path"))
        .unwrap();
    assert_eq!(line.attribute("d").unwrap().matches('L').count(), 3);
    let crossing = line_over_window()?;
    assert!(crossing.contains("stroke=\"#ff1122\""));
    Ok(())
}

fn line_over_window() -> Result<String> {
    line([10, 0], [1, 2]).x_range(3..=4).color("#ff1122").svg()
}

#[test]
fn lttb_index_arithmetic_handles_all_small_run_lengths() -> Result<()> {
    for n in 3..120 {
        let points: Vec<_> = (0..n).map(|i| (i as f64, (i as f64).sin())).collect();
        for limit in 3..=n {
            let sampled = downsample(&points, limit)?;
            assert_eq!(sampled.len(), limit);
            assert!(sampled.windows(2).all(|p| p[0].0 < p[1].0));
            assert_eq!(sampled[0], points[0]);
            assert_eq!(sampled[limit - 1], points[n - 1]);
        }
    }
    Ok(())
}

#[test]
fn tooltip_mappings_and_grid_styles_are_safe() -> Result<()> {
    let svg = records([(1, 2, "A & B"), (2, 3, "<tag>")])
        .x(|r| r.0)
        .y(|r| r.1)
        .tooltip(|r| r.2)
        .scatter()
        .x_axis(
            Axis::new()
                .label("X")
                .color("#123456")
                .tick_length(5.)
                .grid(Paint::stroke("#abc", 1.3).dash(Dash::DashDot)),
        )
        .svg()?;
    assert!(svg.contains("<title>A &amp; B</title>"));
    assert!(svg.contains("<title>&lt;tag&gt;</title>"));
    assert!(svg.contains("stroke-dasharray=\"7 4 1 4\""));
    assert!(svg.contains("fill=\"#123456\""));
    assert!(
        scatter_map([0, 1], [0, 2], [5, 7], Palette::magma())
            .svg()?
            .contains("1, 2 · 7")
    );
    Ok(())
}

#[test]
fn partial_panel_overrides_do_not_reset_the_parent_theme() -> Result<()> {
    let svg = grid(1)
        .theme(Theme::dark())
        .panel(plot([0, 1]).palette(Palette::gray()))
        .svg()?;
    assert!(!svg.contains("fill=\"#ffffff\""));
    assert!(svg.contains("stroke=\"#101419\""));
    Ok(())
}
