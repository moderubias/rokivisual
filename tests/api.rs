use rokivisual::{
    Error,
    kernix::{matrix, tensor},
    nodix::prelude::{Graph, indexed},
    prelude::*,
};

#[test]
fn equivalent_inputs_render_identically() {
    let y = vec![2, 1, 5];
    let xy = [(0, 2.), (1, 1.), (2, 5.)];
    let svg = plot(&y).svg().unwrap();
    assert_eq!(svg, plot(xy.as_slice()).svg().unwrap());
    assert_eq!(svg, plot(y.iter().enumerate()).svg().unwrap());
    assert_eq!(svg, plot((0..3, &y)).svg().unwrap());
    assert_eq!(svg, line([0_f32, 1., 2.], y).svg().unwrap());
}

#[test]
fn tensor_columns_mix_with_arrays() {
    let y = tensor![3.0_f32, 1.0, 2.0].unwrap();
    let x = tensor![0.0, 1.0, 2.0].unwrap();
    let svg = plot([3, 1, 2]).svg().unwrap();
    assert_eq!(svg, plot(&y).svg().unwrap());
    assert_eq!(svg, line(&x, &y).svg().unwrap());
    assert_eq!(svg, plot((0..3, &y)).svg().unwrap());
    assert_eq!(
        scatter(&x, [3, 1, 2]).svg().unwrap(),
        scatter(0..3, &y).svg().unwrap()
    );
    assert!(matches!(
        heatmap(&x).svg(),
        Err(Error::Rank {
            expected: 2,
            actual: 1
        })
    ));
}

#[test]
fn heatmap_uses_logical_indices_and_owns_its_data() {
    let chart = {
        let a = matrix![1., 2., 3.; 4., 5., 6.].unwrap();
        assert!(matches!(
            plot(&a).svg(),
            Err(Error::Rank {
                expected: 1,
                actual: 2
            })
        ));
        heatmap(&a.transpose().unwrap())
    };
    let svg = chart.svg().unwrap();
    assert!(svg.contains("<title>[0, 1] 4</title>"));
    assert!(svg.contains("<title>[2, 0] 3</title>"));
}

#[test]
fn network_preserves_isolates_and_merges_opposite_arcs() {
    let g = Graph::from_edges(3, [(0, 1)]).unwrap();
    let svg = network(&g).svg().unwrap();
    assert_eq!(svg.matches("<path ").count(), 1);
    assert_eq!(svg.matches("<circle ").count(), 3);
    let path = indexed(4, |i| (i < 3).then_some(i + 1));
    let svg = network(&path).directed().svg().unwrap();
    assert_eq!(svg.matches("rotate(").count(), 3);
    let bad = indexed(1, |_| [1]);
    assert!(matches!(network(&bad).svg(), Err(Error::InvalidNode(_))));
}

#[test]
fn mismatches_stop_at_the_first_missing_coordinate() {
    assert!(matches!(
        line(0.., [1, 2]).svg(),
        Err(Error::Length {
            paired: 2,
            longer: "x"
        })
    ));
    assert!(matches!(
        bars(["a"], [1, 2]).svg(),
        Err(Error::Length {
            paired: 1,
            longer: "y"
        })
    ));
}

#[test]
fn gaps_split_lines_and_single_points_stay_visible() {
    let svg = plot([0., 1., f64::NAN, 1., 2., f64::INFINITY, 5.])
        .svg()
        .unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let series = doc
        .descendants()
        .find(|n| n.attribute("data-series") == Some("0"))
        .unwrap();
    let path = series
        .children()
        .find(|n| n.has_tag_name("path"))
        .unwrap()
        .attribute("d")
        .unwrap();
    assert_eq!(path.matches('M').count(), 2);
    assert_eq!(svg.matches("<circle ").count(), 1);
    assert!(!svg.contains("NaN"));
    assert!(plot([42]).svg().unwrap().contains("<title>0, 42</title>"));
}

#[test]
fn chart_and_series_options_have_separate_scope() {
    let chart = line([0, 1], [1, 2])
        .label("A")
        .color("#123456")
        .scatter([0], [3])
        .label("B")
        .color("#abcdef")
        .title("Title")
        .x_label("Time")
        .y_label("Speed");
    let svg = chart.svg().unwrap();
    for label in ["A", "B", "Title", "Time", "Speed"] {
        assert!(svg.contains(&format!(">{label}</text>")));
    }
    assert!(svg.contains("stroke=\"#123456\""));
    assert!(svg.contains("fill=\"#abcdef\""));
    assert_eq!(svg, chart.svg().unwrap());
}

#[test]
fn svg_text_is_escaped_and_attributes_cannot_be_injected() {
    let svg = bars(["<script>"], [2])
        .title("A & B\0")
        .label("a<b")
        .svg()
        .unwrap();
    assert!(svg.contains("A &amp; B�"));
    assert!(svg.contains("&lt;script&gt;"));
    assert!(!svg.contains("<script>"));
    assert!(matches!(
        plot([1]).color("red\" onload=\"bad").svg(),
        Err(Error::InvalidColor(_))
    ));
}

#[test]
fn errors_surface_at_output() {
    assert!(matches!(plot([f64::NAN]).svg(), Err(Error::Empty)));
    assert!(matches!(plot(0..0).svg(), Err(Error::Empty)));
    assert!(matches!(
        curve(1.0..=1.0, f64::sin).svg(),
        Err(Error::InvalidRange)
    ));
    assert!(matches!(
        grid(0).panel(plot([1])).svg(),
        Err(Error::ZeroColumns)
    ));
    assert!(matches!(
        grid(2).size(240, 300).panel(plot([1])).svg(),
        Err(Error::TooSmall)
    ));
    assert!(matches!(
        plot([1]).save("file.unsupported"),
        Err(Error::UnsupportedFormat)
    ));
}

#[test]
fn failed_render_preserves_existing_file() {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("rokivisual-test-{}.svg", std::process::id()));
    let chart = grid(2).panel(plot([0, 1])).panel(bars(["a", "b"], [1, -1]));
    chart.save(&path).unwrap();
    assert!(line([1], [1, 2]).save(&path).is_err());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        chart.svg().unwrap()
    );
    std::fs::remove_file(path).unwrap();
}

#[test]
fn large_offsets_do_not_collapse_neighboring_tick_labels() {
    let svg = plot([1e9, 1e9 + 1.0]).svg().unwrap();
    let labels: Vec<_> = svg
        .split("<text ")
        .skip(1)
        .filter(|s| s.contains("text-anchor=\"end\""))
        .map(|s| s.split_once('>').unwrap().1.split('<').next().unwrap())
        .collect();
    assert!(labels.len() >= 2);
    assert!(labels.windows(2).all(|pair| pair[0] != pair[1]));
}

#[test]
fn matrix_columns_use_logical_order_and_can_be_named_together() {
    let t = matrix![1.,2.,3.;4.,5.,6.].unwrap();
    let figure = plot_columns(&t.transpose().unwrap()).labels(["a", "b"]);
    assert_eq!(
        figure.svg().unwrap(),
        plot([1, 2, 3])
            .label("a")
            .plot([4, 5, 6])
            .label("b")
            .svg()
            .unwrap()
    );
    assert!(plot_columns(&t).labels(["a", "b"]).svg().is_err());
}

#[test]
fn automatic_simplification_can_be_disabled_and_skips_steps() {
    let n = 5000;
    let count = |c: Chart| {
        let svg = c.svg().unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        doc.descendants()
            .find(|e| e.has_attribute("data-series"))
            .unwrap()
            .descendants()
            .find(|e| e.has_tag_name("path"))
            .unwrap()
            .attribute("d")
            .unwrap()
            .matches('L')
            .count()
            + 1
    };
    assert!(count(plot(0..n)) < 20);
    assert_eq!(count(plot(0..n).simplify(0.)), n);
    assert_eq!(count(step(0..n, 0..n, Step::After)), n * 2 - 1);
    assert!(plot(0..n).simplify(-1.).svg().is_err());
}

#[test]
fn nonfinite_coordinates_are_never_written_into_svg() {
    for scale in [Scale::Linear, Scale::Log10, Scale::Sqrt, Scale::SymLog(0.2)] {
        for y in [
            vec![1., 1., 1.],
            vec![1., f64::NAN, 0.001],
            vec![1e-200, 1e-210, 1e-199],
            vec![1e200, 1e201, 1e202],
        ] {
            let svg = plot(y).y_scale(scale).svg().unwrap();
            let doc = roxmltree::Document::parse(&svg).unwrap();
            for node in doc.descendants().filter(|n| n.is_element()) {
                for attr in node.attributes() {
                    assert!(
                        !attr.value().contains("NaN") && !attr.value().contains("inf"),
                        "{}",
                        attr.value()
                    );
                }
            }
        }
    }
}
