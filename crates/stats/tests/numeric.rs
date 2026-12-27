use rokivisual_stats::*;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} != {b}");
}
#[test]
fn bins_have_consistent_edges_mass_and_cumulative_weight() {
    let v = [0., 0.5, 1., 2., 3., 5., f64::NAN];
    let h = Hist::new([0., 1., 3.]).compute(&v).unwrap();
    assert_eq!(h.heights, [2., 3.]);
    let h = Hist::new([0., 1., 3.])
        .stat(Stat::Density)
        .compute(&v)
        .unwrap();
    near(h.heights[0] + 2. * h.heights[1], 1.);
    let weighted = Hist::new(2)
        .weights([2., 3., 5.])
        .stat(Stat::Probability)
        .cumulative(true)
        .compute(&[0., 1., 2.])
        .unwrap();
    assert_eq!(weighted.heights, [0.2, 1.]);
    assert!(Hist::new(0).compute(&v).is_err());
    assert!(Hist::new([1., 1., 2.]).compute(&v).is_err());
    assert!(Hist::new(3).weights([1., -2.]).compute(&[0., 1.]).is_err());
}

#[test]
fn distribution_statistics_and_ties() {
    let v = [1., 2., 2., 3., 4., 5., 100.];
    let stats = BoxStats::from_data(&v).unwrap();
    assert_eq!(stats.summary.median, 3.);
    assert_eq!(stats.summary.q1, 2.);
    assert_eq!(stats.whiskers, (1., 5.));
    assert_eq!(stats.outliers, [100.]);
    assert_eq!(
        ecdf(&[2., 1., 1., 2.]).unwrap(),
        [(1., 0.), (1., 0.5), (2., 1.)]
    );
    near(quantile(&[1., 2., 3., 4.], 0.25).unwrap(), 1.75);
    let s = estimate(&[2., 4., 6., 8.], Estimator::Mean, Interval::StdError).unwrap();
    near(s.value, 5.);
    near(s.high, 5. + (5_f64 / 3.).sqrt());
    let ci = Interval::Bootstrap(Bootstrap::default());
    let a = estimate(&v, Estimator::Median, ci).unwrap();
    let b = estimate(&v, Estimator::Median, ci).unwrap();
    assert_eq!((a.low, a.high), (b.low, b.high));
    assert!(a.low <= a.value && a.value <= a.high);
}

#[test]
fn kde_integrates_to_unit_mass_and_handles_constants() {
    let cfg = Kde::default().cut(7.).points(1024);
    let d = cfg.compute(&[-2., -1., 0., 1., 2.]).unwrap();
    near(
        d.windows(2)
            .map(|p| (p[1].0 - p[0].0) * (p[1].1 + p[0].1) * 0.5)
            .sum(),
        1.,
    );
    assert!(cfg.compute(&[1., 1.]).is_err());
    assert!(cfg.bandwidth(0.1).compute(&[1., 1.]).is_ok());
}

#[test]
fn centered_kernix_fit_and_regression_band() {
    let points: Vec<_> = (0..10)
        .map(|i| (1e9 + i as f64, 3. * i as f64 - 7.))
        .collect();
    let fit = polyfit(&points, 1).unwrap();
    near(fit.slope().unwrap(), 3.);
    near(fit.r_squared.unwrap(), 1.);
    near(fit.predict(1e9 + 11.), 26.);
    near(pearson(&points).unwrap(), 1.);
    let ci = regression_band(&points, &[1e9 + 2.], Bootstrap::default()).unwrap();
    assert!((ci[0].1 + 1.).abs() < 1e-5 && (ci[0].2 + 1.).abs() < 1e-5);
    let quadratic = polyfit(&[(-2., 4.), (-1., 1.), (0., 0.), (1., 1.), (2., 4.)], 2).unwrap();
    near(quadratic.predict(3.), 9.);
    assert!(polyfit(&[(1., 1.), (1., 2.)], 1).is_err());
}

#[test]
fn bivariate_bins_conserve_observations() {
    let points: Vec<_> = (0..500)
        .map(|i| ((i % 19) as f64, (i % 13) as f64))
        .collect();
    for shape in [BinShape::Rect, BinShape::Hex] {
        let bins = Binned::compute(&points, 6, 9, shape).unwrap();
        assert_eq!(bins.cells.iter().map(|b| b.count).sum::<usize>(), 500);
    }
}

#[test]
fn hierarchical_clustering_preserves_ids_and_correct_distances() {
    let rows = vec![vec![0.], vec![8.], vec![1.], vec![10.]];
    for (method, last) in [
        (Linkage::Single, 7.),
        (Linkage::Complete, 10.),
        (Linkage::Average, 8.5),
    ] {
        let d = Dendrogram::fit(&rows, Distance::Euclidean, method).unwrap();
        let mut order = d.order().to_vec();
        order.sort();
        assert_eq!(order, [0, 1, 2, 3]);
        assert_eq!(d.merges().len(), 3);
        assert_eq!(d.merges()[2].count, 4);
        near(d.merges()[2].distance, last);
        for (i, m) in d.merges().iter().enumerate() {
            assert!(m.left < 4 + i && m.right < 4 + i);
        }
    }
    let ties = vec![vec![1., 2., 3.]; 6];
    let d = Dendrogram::fit(&ties, Distance::Correlation, Linkage::Average).unwrap();
    assert_eq!(d.merges().len(), 5);
    near(d.merges()[4].distance, 0.);
}

#[test]
fn product_kernel_conserves_mass_and_uses_correct_tensor_orientation() {
    let points = [(1., -2.), (1., -2.)];
    let cfg = Kde2d::default().shape(65, 49).cut(7.).bandwidth(0.5, 1.5);
    let g = cfg.compute(&points).unwrap();
    let mass = g.density.iter().sum::<f64>() * (g.x[1] - g.x[0]) * (g.y[1] - g.y[0]);
    near(mass, 1.);
    near(g.density[24 * 65 + 32], 1. / (std::f64::consts::TAU * 0.75));
    let limits = g.thresholds(&[0.5, 0.9]).unwrap();
    assert!(limits[1] > limits[0]);
    assert!(g.thresholds(&[1.2]).is_err());
}
