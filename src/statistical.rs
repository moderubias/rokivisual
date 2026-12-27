use crate::{Chart, Grid, Heatmap, bars::categories, chart, grid, heatmap_rows};
use rokivisual_core::*;
use rokivisual_plot::{self as layers, Colorbar};
use rokivisual_stats::{
    self as stats, BinShape, Binned, Bins, Bootstrap, Distribution, Estimator, Hist, Interval, Kde,
    Stat,
};

/// Bin numeric observations into a fixed count, automatic bins, or explicit edges.
pub fn hist<K>(data: impl Column<K>, bins: impl Into<Bins>) -> Chart {
    chart().hist(data, bins)
}
/// Draw a configured histogram including optional weights and normalization.
pub fn histogram<K>(data: impl Column<K>, options: Hist) -> Chart {
    chart().histogram(data, options)
}
/// Estimate a smooth density using the default Gaussian kernel.
pub fn kde<K>(data: impl Column<K>) -> Chart {
    chart().kde(data)
}
/// Draw the empirical CDF with one jump at each distinct observation.
pub fn ecdf<K>(data: impl Column<K>) -> Chart {
    chart().ecdf(data)
}
/// Draw counts in a rectangular grid of (nx, ny) bins.
pub fn hist2d<X, Y>(x: impl Column<X>, y: impl Column<Y>, bins: (usize, usize)) -> Chart {
    binned(x, y, bins, BinShape::Rect, Palette::viridis())
}
/// Bin observations on a staggered hexagonal lattice.
pub fn hexbin<X, Y>(x: impl Column<X>, y: impl Column<Y>, bins: usize) -> Chart {
    binned(x, y, (bins, bins), BinShape::Hex, Palette::viridis())
}
/// Configure two-dimensional binning, shape and color scale.
pub fn binned<X, Y>(
    x: impl Column<X>,
    y: impl Column<Y>,
    bins: (usize, usize),
    shape: BinShape,
    palette: Palette,
) -> Chart {
    match (x, y)
        .points()
        .and_then(|v| Binned::compute(&v, bins.0, bins.1, shape))
    {
        Ok(b) => {
            let max = b.max_count() as f64;
            chart()
                .layer(b.layer(palette.clone()))
                .colorbar(Colorbar::new(palette, 0., max).label("n"))
                .grid_lines(GridLines::None)
        }
        Err(e) => chart().fail(e),
    }
}

impl Chart {
    /// Bin numeric observations into a fixed count, automatic bins, or explicit edges.
    pub fn hist<K>(self, data: impl Column<K>, bins: impl Into<Bins>) -> Self {
        self.histogram(data, Hist::new(bins))
    }
    /// Draw a configured histogram including optional weights and normalization.
    pub fn histogram<K>(self, data: impl Column<K>, options: Hist) -> Self {
        self.try_layer(values(data).and_then(|v| options.compute(&v)?.layer(false)))
    }
    /// Estimate a smooth density using the default Gaussian kernel.
    pub fn kde<K>(self, data: impl Column<K>) -> Self {
        self.density(data, Kde::default())
    }
    /// Add a Gaussian density with explicit bandwidth or sampling settings.
    pub fn density<K>(self, data: impl Column<K>, options: Kde) -> Self {
        self.try_layer(values(data).and_then(|v| layers::line(options.compute(&v)?, None)))
    }
    /// Draw the empirical CDF with one jump at each distinct observation.
    pub fn ecdf<K>(self, data: impl Column<K>) -> Self {
        self.try_layer(values(data).and_then(|v| stats::ecdf_layer(&v)))
    }
    /// Place short strokes along the lower edge at the observed x positions.
    pub fn rug<K>(self, data: impl Column<K>) -> Self {
        self.try_layer(values(data).and_then(|v| stats::rug(&v)))
            .width(1.)
            .opacity(0.55)
    }
    /// Draw one distribution glyph per named group.
    pub fn distribution<K>(
        self,
        groups: impl IntoIterator<Item = (impl ToString, impl Column<K>)>,
        kind: Distribution,
    ) -> Self {
        let mut c = self;
        let mut names = Vec::new();
        for (i, (name, g)) in groups.into_iter().enumerate() {
            c = c.try_layer(values(g).and_then(|v| stats::category(i, &v, kind)));
            names.push(name.to_string());
        }
        categories(c, names, false)
    }
    /// Add a least-squares polynomial fitted with a centered, scaled design.
    pub fn fit<X, Y>(self, x: impl Column<X>, y: impl Column<Y>, degree: usize) -> Self {
        self.try_layer((x, y).points().and_then(|p| fitted_line(&p, degree)))
    }
}

fn fitted_line(points: &[Point], degree: usize) -> Result<layers::Layer> {
    let fit = stats::polyfit(points, degree)?;
    let domain = layers::Bounds::points(points)?.x;
    let n = if degree <= 1 { 1 } else { 256 };
    let p = (0..=n)
        .map(|i| {
            let x = domain.lo + domain.span() * (i as f64 / n as f64);
            (x, fit.predict(x))
        })
        .collect();
    layers::line(p, None)
}

/// Least-squares regression and a deterministic pointwise 95% pairs bootstrap band.
pub fn regplot<X, Y>(x: impl Column<X>, y: impl Column<Y>) -> Chart {
    regression(x, y, Some(Bootstrap::default()))
}
/// Draw paired data and a fitted line with an optional bootstrap interval.
pub fn regression<X, Y>(x: impl Column<X>, y: impl Column<Y>, ci: Option<Bootstrap>) -> Chart {
    let v = match (x, y).points().and_then(|p| stats::finite_pairs(&p)) {
        Ok(v) => v,
        Err(e) => return chart().fail(e),
    };
    let mut c = chart()
        .try_layer(layers::scatter(v.clone(), None, None))
        .opacity(0.72);
    if let Some(config) = ci {
        let d = match layers::Bounds::points(&v) {
            Ok(b) => b.x,
            Err(e) => return c.fail(e),
        };
        let xs: Vec<_> = (0..=80).map(|i| d.lo + d.span() * i as f64 / 80.).collect();
        c = c
            .try_layer(stats::regression_band(&v, &xs, config).and_then(layers::band))
            .opacity(0.18);
    }
    let c = c.try_layer(fitted_line(&v, 1));
    if ci.is_some() { c.link_previous() } else { c }
}
/// Plot observed minus fitted values against the original x coordinates.
pub fn residplot<X, Y>(x: impl Column<X>, y: impl Column<Y>, degree: usize) -> Chart {
    let points = (x, y).points().and_then(|p| {
        let fit = stats::polyfit(&p, degree)?;
        Ok(p.into_iter()
            .map(|(x, y)| (x, y - fit.predict(x)))
            .collect::<Vec<_>>())
    });
    chart()
        .try_layer(points.and_then(|v| layers::scatter(v, None, None)))
        .hline(0.)
        .y_label("Residual")
}
/// Compare medians, quartiles, whiskers and outliers by category.
pub fn boxplot<K>(groups: impl IntoIterator<Item = (impl ToString, impl Column<K>)>) -> Chart {
    chart().distribution(groups, Distribution::Box)
}
/// Draw nested intervals using successively more extreme quantiles.
pub fn boxenplot<K>(groups: impl IntoIterator<Item = (impl ToString, impl Column<K>)>) -> Chart {
    chart().distribution(groups, Distribution::Boxen)
}
/// Show a mirrored kernel density with an internal quartile summary.
pub fn violinplot<K>(groups: impl IntoIterator<Item = (impl ToString, impl Column<K>)>) -> Chart {
    chart().distribution(groups, Distribution::Violin(Kde::default()))
}
/// Show all observations with reproducible horizontal jitter.
pub fn stripplot<K>(groups: impl IntoIterator<Item = (impl ToString, impl Column<K>)>) -> Chart {
    chart().distribution(
        groups,
        Distribution::Strip {
            jitter: 0.23,
            seed: 42,
        },
    )
}
/// Pack observation markers within each category in display coordinates.
pub fn swarmplot<K>(groups: impl IntoIterator<Item = (impl ToString, impl Column<K>)>) -> Chart {
    chart().distribution(groups, Distribution::Swarm)
}
/// Plot one point estimate and interval per group.
pub fn pointplot<K>(
    groups: impl IntoIterator<Item = (impl ToString, impl Column<K>)>,
    estimator: Estimator,
    interval: Interval,
) -> Chart {
    summary_plot(groups, estimator, interval, false)
}
/// Estimates displayed as bars with optional interval caps.
pub fn barplot<K>(
    groups: impl IntoIterator<Item = (impl ToString, impl Column<K>)>,
    estimator: Estimator,
    interval: Interval,
) -> Chart {
    summary_plot(groups, estimator, interval, true)
}
fn summary_plot<K>(
    groups: impl IntoIterator<Item = (impl ToString, impl Column<K>)>,
    estimator: Estimator,
    interval: Interval,
    bars: bool,
) -> Chart {
    let mut labels = Vec::new();
    let mut pts = Vec::new();
    for (i, (name, g)) in groups.into_iter().enumerate() {
        let e = match values(g).and_then(|v| stats::estimate(&v, estimator, interval)) {
            Ok(e) => e,
            Err(e) => return chart().fail(e),
        };
        labels.push(name.to_string());
        pts.push((i as f64, e.value, e.low, e.high));
    }
    if !bars {
        return categories(chart().interval(pts, false), labels, false);
    }
    let mut c = crate::bars(labels, pts.iter().map(|p| p.1));
    if !matches!(interval, Interval::None) {
        c = c
            .interval(pts, false)
            .link_previous()
            .color("#485a6f")
            .marker(Marker::None)
            .width(1.7);
    }
    c
}

fn columns<K>(
    input: impl IntoIterator<Item = (impl ToString, impl Column<K>)>,
) -> Result<Vec<(String, Vec<f64>)>> {
    let mut out = Vec::new();
    let mut n = None;
    for (name, data) in input {
        let v = values(data)?;
        check_len(*n.get_or_insert(v.len()), v.len(), "observations")?;
        out.push((name.to_string(), v));
    }
    if out.is_empty() || n == Some(0) {
        return Err(Error::Empty);
    }
    Ok(out)
}

/// Place pairwise scatter plots off the diagonal and histograms on it.
pub fn pairplot<K>(
    input: impl IntoIterator<Item = (impl ToString, impl Column<K>)>,
) -> Chart<Grid> {
    let cols = match columns(input) {
        Ok(v) => v,
        Err(e) => return grid(1).fail(e),
    };
    let n = cols.len();
    let mut g = grid(n).align().size(320 * n as u32, 285 * n as u32);
    for (row, (yn, y)) in cols.iter().enumerate() {
        for (col, (xn, x)) in cols.iter().enumerate() {
            let mut p = if row == col {
                hist(x, Bins::Auto).opacity(0.8)
            } else {
                crate::scatter(x, y).marker_size(2.8).opacity(0.72)
            };
            if row + 1 == n {
                p = p.x_label(xn);
            }
            if col == 0 {
                p = p.y_label(yn);
            }
            g = g.panel(p);
        }
    }
    g
}

/// Bivariate scatter with aligned horizontal and vertical marginal densities.
pub fn jointplot<X, Y>(x: impl Column<X>, y: impl Column<Y>) -> Chart<Grid> {
    let p = match (x, y).points().and_then(|p| stats::finite_pairs(&p)) {
        Ok(p) => p,
        Err(e) => return grid(1).fail(e),
    };
    let (a, b): (Vec<_>, Vec<_>) = p.into_iter().unzip();
    let config = Hist::new(Bins::Auto).stat(Stat::Density);
    let top = histogram(&a, config.clone()).x_axis(Axis::new().visible(false).padding(0.025));
    let right = chart()
        .try_layer(config.compute(&b).and_then(|h| h.layer(true)))
        .y_axis(Axis::new().visible(false).padding(0.06));
    let r = stats::pearson(&a.iter().copied().zip(b.iter().copied()).collect::<Vec<_>>());
    let note = crate::note(r.map_or_else(|_| "r undefined".to_string(), |r| format!("r = {r:.3}")));
    grid(2)
        .align()
        .panel(top)
        .panel(note)
        .panel(crate::scatter(a, b))
        .panel(right)
        .heights([1., 3.])
        .widths([3., 1.])
        .size(880, 760)
}

/// Color a symmetric matrix of pairwise-complete Pearson correlations.
pub fn corrplot<K>(
    input: impl IntoIterator<Item = (impl ToString, impl Column<K>)>,
) -> Chart<Heatmap> {
    let cols = match columns(input) {
        Ok(v) => v,
        Err(e) => return crate::heatmap::error(e),
    };
    let names: Vec<_> = cols.iter().map(|p| &p.0).collect();
    let correlations = cols.iter().map(|(_, a)| {
        cols.iter()
            .map(|(_, b)| {
                stats::pearson(&a.iter().copied().zip(b.iter().copied()).collect::<Vec<_>>())
                    .unwrap_or(f64::NAN)
            })
            .collect::<Vec<_>>()
    });
    heatmap_rows(correlations)
        .value_range(-1., 1.)
        .square(true)
        .colormap(Palette::diverging())
        .value_format(Format::Fixed(2))
        .x_labels(&names)
        .y_labels(&names)
}

/// Draw a bivariate KDE with approximate 50%, 80% and 95% mass contours.
#[cfg(feature = "science")]
pub fn kde2d<X, Y>(x: impl Column<X>, y: impl Column<Y>) -> Chart {
    density2d(x, y, stats::Kde2d::default(), &[0.5, 0.8, 0.95])
}
/// Select bandwidth, grid resolution and enclosed probability levels.
#[cfg(feature = "science")]
pub fn density2d<X, Y>(
    x: impl Column<X>,
    y: impl Column<Y>,
    options: stats::Kde2d,
    masses: &[f64],
) -> Chart {
    let result = (x, y).points().and_then(|points| {
        let d = options.compute(&points)?;
        let thresholds = d.thresholds(masses)?;
        let field = crate::Field::new(d.x, d.y, d.density)?;
        Ok((field, thresholds))
    });
    match result {
        Ok((f, thresholds)) => crate::filled_contours(
            &f,
            thresholds.clone(),
            Palette::new(["#f6fafc", "#b2deef", "#57b5c2", "#217498", "#18355c"]),
        )
        .contour(&f, thresholds)
        .width(0.9)
        .color("#1e3558"),
        Err(e) => chart().fail(e),
    }
}
