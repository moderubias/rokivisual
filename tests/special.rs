use rokivisual::{Result, nodix::prelude::Graph, prelude::*};

#[test]
fn radial_and_categorical_charts() -> Result<()> {
    let radial = radar(["A", "B", "C"], [1, 2, 3])
        .label("one")
        .radar([3, 1, 2])
        .label("two")
        .svg()?;
    assert_eq!(radial.matches("data-series").count(), 2);
    assert!(polar([0., 1.], [1, 2]).svg()?.contains("90°"));
    assert!(
        donut(["X", "Y"], [3, 1])
            .center_text("four")
            .svg()?
            .contains("75.0%")
    );
    assert!(pie(["a", "b"], [0, 0]).svg().is_err());
    assert!(pie(["a", "b"], [2, -1]).svg().is_err());
    assert!(radar(["A", "B"], [1, 2]).svg().is_err());
    let groups = [("alpha", [10, -5]), ("beta", [20, -15])];
    let labels = ["X", "Y"];
    for chart in [
        grouped_bars(labels, groups),
        stacked_bars(labels, groups),
        bar_groups(labels, groups, BarMode::Percent, true),
        countplot(["X", "X", "Y"]),
        waterfall(labels, [10, -2]),
        barh(labels, [-5, 2]),
    ] {
        let svg = chart.value_labels(true).svg()?;
        assert!(svg.contains(">X</text>") && svg.contains(">Y</text>"));
    }
    assert!(stairs([1, 2], [0, 1]).svg().is_err());
    assert!(timeline([("bad", 2, 1)]).svg().is_err());
    Ok(())
}

#[test]
fn force_layout_is_deterministic_and_validates_node_styles() -> Result<()> {
    let g = Graph::from_edges(5, [(1, 2), (2, 3), (3, 4), (1, 4), (0, 0)]).unwrap();
    let n = network(&g)
        .layout(NetworkLayout::Force(30))
        .node_labels(["A", "B", "C", "D", "E"]);
    assert_eq!(n.svg()?, n.svg()?);
    assert!(n.node_colors(["red"]).svg().is_err());
    Ok(())
}

#[cfg(feature = "science")]
#[test]
fn spatial_series_and_field_layers_produce_valid_svg() -> Result<()> {
    let p = [(0., 0., 0.), (1., 0., 1.), (1., 1., 0.), (0., 1., 1.)];
    let f = Field::sample(-1.0..=1., -1.0..=1., (7, 7), |x, y| x * x + y * y)?;
    let mesh = Mesh::new(p.into(), vec![[0, 1, 2], [0, 2, 3]])?;
    let wind = VectorField::sample(-1.0..=1., -1.0..=1., (8, 8), |x, y| (-y, x))?;
    for fig in [
        plot3d(p),
        bar3d(p),
        scatter3d(p),
        stem3d(p),
        quiver3d([(p[0], p[1])]),
        voxels([(0, 1, 2), (1, 1, 2)]),
        surface(&f),
        wireframe(&f),
        surface(&mesh),
    ] {
        roxmltree::Document::parse(&fig.view(25., 65.).svg()?).unwrap();
    }
    for layer in [
        triplot(&mesh),
        tripcolor(&mesh, Palette::magma()),
        pcolormesh(&f),
        contourf(&mesh, 5),
        contour(&f, 4),
        streamplot(&wind, 8),
        quiver(wind.vectors()),
    ] {
        let svg = layer.svg()?;
        assert!(svg.contains("data-series"));
        assert!(!svg.contains("NaN"));
        roxmltree::Document::parse(&svg).unwrap();
    }
    Ok(())
}

#[cfg(feature = "finance")]
#[test]
fn trading_sessions_share_identical_time_coordinates() -> Result<()> {
    let candles: Vec<_> = (0..32)
        .map(|i| Candle::new(i * 10, 3., 5., 1., 3. + (i as f64).sin()).volume(200.))
        .collect();
    let figure = market(&candles)
        .compact(true)
        .sma(8)
        .ema(4)
        .rsi(8)
        .volume()
        .vwap()
        .build();
    let svg = figure.svg()?;
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let panels: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_attribute("data-domain"))
        .collect();
    assert_eq!(panels.len(), 3);
    for p in &panels[1..] {
        assert_eq!(p.attribute("x"), panels[0].attribute("x"));
        assert_eq!(p.attribute("width"), panels[0].attribute("width"));
    }
    assert!(svg.contains("310   O"));
    assert!(candlestick([(0, 3., 2., 1., 4.)]).svg().is_err());
    assert!(ohlc(&candles).svg()?.contains("O 3"));
    Ok(())
}

#[cfg(feature = "science")]
#[test]
fn additional_spatial_marks_and_missing_cells() -> Result<()> {
    let svg = barbs([(0., 0., 0., 0.), (1., 1., 30., 40.), (2., 2., 65., 0.)]).svg()?;
    assert!(svg.contains("<circle"));
    let lower = [(0., 0., 0.), (1., 1., 0.), (2., 2., 0.)];
    let upper = [(0., 0., 1.), (1., 1., 2.), (2., 2., 1.)];
    assert!(fill_between3d(lower, upper).svg()?.contains("Z\""));
    assert!(fill_between3d(lower, &upper[..2]).svg().is_err());
    let f = Field::new([0., 1.], [0., 1.], [0., 1., f64::NAN, 2.])?;
    assert_eq!(f.mesh().triangles().count(), 1);
    Ok(())
}

#[cfg(feature = "stats")]
#[test]
fn clustered_axis_labels_stay_with_their_observations() -> Result<()> {
    let a = rokivisual::kernix::matrix![0.,1.,0.2;8.,9.,8.1;0.1,1.05,0.25].unwrap();
    let svg = clustermap(&a)
        .x_labels(["A", "B", "C"])
        .y_labels(["D", "E", "F"])
        .svg()?;
    for s in ["A", "B", "C", "D", "E", "F"] {
        assert!(svg.contains(&format!(">{s}</text>")));
    }
    assert!(svg.contains("<title>[1, 2] 8.1</title>"));
    assert!(svg.contains("n = 3"));
    Ok(())
}
