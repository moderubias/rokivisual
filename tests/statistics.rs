#![cfg(feature = "stats")]
use rokivisual::Result;
use rokivisual::prelude::*;
#[test]
fn groups_remain_consistent_between_facets() -> Result<()> {
    let data = [
        ("A", "Test", 0., 1.),
        ("A", "Control", 0., 2.),
        ("B", "Control", 0., 5.),
    ];
    let figure = records(&data)
        .x(|r| r.2)
        .y(|r| r.3)
        .hue(|r| r.1)
        .facet(2, |r| r.0)
        .scatter()
        .share_x()
        .share_y()
        .palette(Palette::new(["#123456", "#abcdef"]));
    let svg = figure.svg()?;
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let colors: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("circle") && n.parent().unwrap().has_attribute("data-series"))
        .map(|n| n.attribute("fill").unwrap())
        .collect();
    assert_eq!(colors, ["#123456", "#abcdef", "#abcdef"]);
    let domains: Vec<_> = doc
        .descendants()
        .filter_map(|n| n.attribute("data-domain"))
        .collect();
    assert_eq!(domains[0], domains[1]);
    Ok(())
}

#[test]
fn distributions_and_relationships_have_real_geometry() -> Result<()> {
    let x = [1., 2., 3., 4., 5., 6.];
    let y = [2., 4., 3., 6., 8., 9.];
    let groups = [("a", x), ("b", y)];
    for c in [
        boxplot(groups),
        boxenplot(groups),
        violinplot(groups),
        stripplot(groups),
        swarmplot(groups),
        pointplot(groups, Estimator::Mean, Interval::StdDev),
        kde(x),
        ecdf(x),
        hist(x, 3),
        hist2d(x, y, (2, 3)),
        hexbin(x, y, 4),
        regplot(x, y),
        residplot(x, y, 1),
        records(x.iter().zip(y))
            .x(|r| r.0)
            .y(|r| r.1)
            .estimate(Estimator::Mean, Interval::None),
    ] {
        let svg = c.svg()?;
        let doc = roxmltree::Document::parse(&svg).unwrap();
        assert!(
            doc.descendants()
                .any(|n| n.has_attribute("data-series") && n.has_children())
        );
    }
    assert!(pairplot(groups).svg()?.contains("data-series"));
    assert!(jointplot(x, y).svg()?.contains("r = "));
    assert!(corrplot(groups).svg()?.contains("1.00"));
    Ok(())
}

#[test]
fn invalid_inputs_return_useful_errors() {
    assert!(records([1, 2]).scatter().svg().is_err());
    assert!(hist([1., 2.], 0).svg().is_err());
    assert!(regplot([0., 0.], [1., 2.]).svg().is_err());
    assert!(pairplot([("A", vec![1]), ("B", vec![1, 2])]).svg().is_err());
    assert!(violinplot([("sample", [5.; 4])]).svg().is_err());
}

#[test]
fn confidence_intervals_and_regressions_are_linked() -> Result<()> {
    let samples = [("one", [0., 1., 2., 3.]), ("two", [4., 6., 8., 12.])];
    let b = barplot(samples, Estimator::Mean, Interval::StdError).svg()?;
    assert_eq!(b.matches("data-series=\"0\"").count(), 2);
    let groups = [
        (0., 2., "A"),
        (1., 3., "A"),
        (2., 4., "A"),
        (0., 4., "B"),
        (1., 3., "B"),
        (2., 2., "B"),
    ];
    let s = records(groups)
        .x(|r| r.0)
        .y(|r| r.1)
        .hue(|r| r.2)
        .regression(Some(Bootstrap::default()))
        .svg()?;
    assert_eq!(s.matches("data-series=\"0\"").count(), 3);
    assert_eq!(s.matches("data-series=\"3\"").count(), 3);
    assert_eq!(s.matches("data-legend=").count(), 2);
    Ok(())
}
