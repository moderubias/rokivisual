use crate::{Chart, Grid, chart, grid, layers};
use rokivisual_core::*;
use std::collections::BTreeMap;

#[derive(Default)]
struct Channel {
    codes: Vec<usize>,
    names: Vec<String>,
}
impl Channel {
    fn new(strings: impl Iterator<Item = String>) -> Self {
        let mut ids = BTreeMap::new();
        let mut names = Vec::new();
        let codes = strings
            .map(|s| {
                *ids.entry(s.clone()).or_insert_with(|| {
                    names.push(s);
                    names.len() - 1
                })
            })
            .collect();
        Self { codes, names }
    }
    fn code(&self, i: usize) -> usize {
        self.codes.get(i).copied().unwrap_or(0)
    }
}

/// Map ordinary records to visual channels using Rust closures. Categories
/// retain encounter order, with the same palette and shapes across facets.
pub struct Records<R> {
    rows: Vec<R>,
    x: Vec<f64>,
    y: Vec<f64>,
    size: Option<Vec<f64>>,
    tooltip: Option<Vec<String>>,
    hue: Channel,
    style: Channel,
    x_axis: Axis,
    y_axis: Axis,
}
/// Start a mapping from a collection of Rust records, including borrowed slices.
pub fn records<R>(rows: impl IntoIterator<Item = R>) -> Records<R> {
    let rows: Vec<_> = rows.into_iter().collect();
    let x = (0..rows.len()).map(|i| i as f64).collect();
    Records {
        rows,
        x,
        y: Vec::new(),
        size: None,
        tooltip: None,
        hue: Channel::default(),
        style: Channel::default(),
        x_axis: Axis::new().padding(0.025),
        y_axis: Axis::new().padding(0.06),
    }
}

/// A set of panels partitioned by a categorical record field.
pub struct Facets<R> {
    table: Records<R>,
    by: Channel,
    columns: usize,
}
#[derive(Clone, Copy)]
enum Kind {
    Scatter,
    Line,
    #[cfg(feature = "stats")]
    Estimate(crate::Estimator, crate::Interval),
    #[cfg(feature = "stats")]
    Regression(Option<crate::Bootstrap>),
}

impl<R> Records<R> {
    /// Map each record to its horizontal coordinate. Defaults to the row index.
    pub fn x<N: Number>(mut self, mut f: impl FnMut(&R) -> N) -> Self {
        self.x = self.rows.iter().map(|r| f(r).to_f64()).collect();
        self
    }
    /// Map each record to its vertical coordinate. Required before drawing.
    pub fn y<N: Number>(mut self, mut f: impl FnMut(&R) -> N) -> Self {
        self.y = self.rows.iter().map(|r| f(r).to_f64()).collect();
        self
    }
    /// Replace the horizontal axis settings for all panels.
    pub fn x_axis(mut self, a: Axis) -> Self {
        self.x_axis = a;
        self
    }
    /// Replace the vertical axis settings for all panels.
    pub fn y_axis(mut self, a: Axis) -> Self {
        self.y_axis = a;
        self
    }
    /// Label the horizontal axis of each panel.
    pub fn x_label(mut self, label: impl Into<String>) -> Self {
        self.x_axis.label = label.into();
        self
    }
    /// Label the vertical axis of each panel.
    pub fn y_label(mut self, label: impl Into<String>) -> Self {
        self.y_axis.label = label.into();
        self
    }
    /// Assign palette slots by the first occurrence of each category.
    pub fn hue<S: ToString>(mut self, mut f: impl FnMut(&R) -> S) -> Self {
        self.hue = Channel::new(self.rows.iter().map(|r| f(r).to_string()));
        self
    }
    /// Distinguish categories by marker shape (scatter) or dash pattern (line).
    pub fn style<S: ToString>(mut self, mut f: impl FnMut(&R) -> S) -> Self {
        self.style = Channel::new(self.rows.iter().map(|r| f(r).to_string()));
        self
    }
    /// Map directly to a marker radius in logical pixels.
    pub fn size<N: Number>(mut self, mut f: impl FnMut(&R) -> N) -> Self {
        self.size = Some(self.rows.iter().map(|r| f(r).to_f64()).collect());
        self
    }
    /// Custom hover text for scatter points. Escaped in SVG and HTML.
    pub fn tooltip<S: ToString>(mut self, mut f: impl FnMut(&R) -> S) -> Self {
        self.tooltip = Some(self.rows.iter().map(|r| f(r).to_string()).collect());
        self
    }
    /// Split by category and wrap the resulting panels after the given number of columns.
    pub fn facet<S: ToString>(self, columns: usize, mut f: impl FnMut(&R) -> S) -> Facets<R> {
        let by = Channel::new(self.rows.iter().map(|r| f(r).to_string()));
        Facets {
            table: self,
            by,
            columns,
        }
    }
    /// Draw the mapped observations as markers, using optional radii and tooltips.
    pub fn scatter(self) -> Chart {
        self.build(0..self.rows.len(), Kind::Scatter)
    }
    /// Connect each group's observations in input order.
    pub fn line(self) -> Chart {
        self.build(0..self.rows.len(), Kind::Line)
    }
    /// Group repeated x values, compute estimates, and draw bands with linked legends.
    #[cfg(feature = "stats")]
    pub fn estimate(self, e: crate::Estimator, interval: crate::Interval) -> Chart {
        self.build(0..self.rows.len(), Kind::Estimate(e, interval))
    }
    /// Fit a line independently per hue/style group, with optional bootstrap bands.
    #[cfg(feature = "stats")]
    pub fn regression(self, ci: Option<crate::Bootstrap>) -> Chart {
        self.build(0..self.rows.len(), Kind::Regression(ci))
    }
    fn build(&self, indices: impl IntoIterator<Item = usize>, kind: Kind) -> Chart {
        if self.rows.is_empty() {
            return chart().fail(Error::Empty);
        }
        if self.y.is_empty() {
            return chart().fail(Error::invalid("records need a y mapping"));
        }
        let mut groups = BTreeMap::<(usize, usize), Vec<usize>>::new();
        for i in indices {
            groups
                .entry((self.hue.code(i), self.style.code(i)))
                .or_default()
                .push(i);
        }
        let mut p = chart()
            .x_axis(self.x_axis.clone())
            .y_axis(self.y_axis.clone());
        for ((hue, style), idx) in groups {
            let names: Vec<_> = [self.hue.names.get(hue), self.style.names.get(style)]
                .into_iter()
                .flatten()
                .map(String::as_str)
                .collect();
            let label = names.join(" · ");
            let points: Vec<_> = idx.iter().map(|&i| (self.x[i], self.y[i])).collect();
            let result = match kind {
                Kind::Scatter => {
                    let sizes = self
                        .size
                        .as_ref()
                        .map(|s| idx.iter().map(|&i| s[i]).collect());
                    let tips = self
                        .tooltip
                        .as_ref()
                        .map(|v| idx.iter().map(|&i| v[i].clone()).collect());
                    layers::scatter_labeled(points, sizes, None, tips)
                }
                Kind::Line => layers::line(points, None),
                #[cfg(feature = "stats")]
                Kind::Regression(ci) => {
                    let (x, y): (Vec<_>, Vec<_>) = points.into_iter().unzip();
                    let mut group = crate::regression(x, y, ci).into_body();
                    if let Some(e) = group.error {
                        return p.fail(e);
                    }
                    let Some(mut line) = group.layers.pop() else {
                        return p.fail(Error::Empty);
                    };
                    for (n, mut layer) in group.layers.into_iter().enumerate() {
                        layer.style.palette_index = Some(hue);
                        layer.style.link_previous = n != 0;
                        if layer.key == layers::Key::Dot {
                            layer.style.marker_size = Some(3.2);
                        }
                        p = p.layer(layer);
                    }
                    line.style.link_previous = true;
                    Ok(line)
                }
                #[cfg(feature = "stats")]
                Kind::Estimate(e, interval) => {
                    let (mut band, line) = match aggregate(points, e, interval) {
                        Ok(result) => result,
                        Err(err) => return p.fail(err),
                    };
                    band.style.palette_index = Some(hue);
                    if !matches!(interval, crate::Interval::None) {
                        p = p.layer(band);
                    }
                    Ok(line)
                }
            };
            let mut layer = match result {
                Ok(l) => l,
                Err(e) => return p.fail(e),
            };
            #[cfg(feature = "stats")]
            if let Kind::Estimate(_, interval) = kind {
                layer.style.link_previous = !matches!(interval, crate::Interval::None);
            }
            layer.style.palette_index = Some(hue);
            layer.style.label = label;
            if matches!(kind, Kind::Scatter) {
                let markers = [
                    Marker::Circle,
                    Marker::Diamond,
                    Marker::Triangle,
                    Marker::Square,
                    Marker::Cross,
                    Marker::Plus,
                    Marker::Star,
                ];
                layer.style.marker = Some(markers[style % markers.len()]);
            } else {
                let dashes = [Dash::Solid, Dash::Dashed, Dash::DashDot, Dash::Dotted];
                layer.style.dash = dashes[style % dashes.len()];
            }
            p = p.layer(layer);
        }
        p
    }
}

impl<R> Facets<R> {
    /// Draw the mapped observations as markers, using optional radii and tooltips.
    pub fn scatter(self) -> Chart<Grid> {
        self.build(Kind::Scatter)
    }
    /// Connect each group's observations in input order.
    pub fn line(self) -> Chart<Grid> {
        self.build(Kind::Line)
    }
    /// Group repeated x values, compute estimates, and draw bands with linked legends.
    #[cfg(feature = "stats")]
    pub fn estimate(self, e: crate::Estimator, interval: crate::Interval) -> Chart<Grid> {
        self.build(Kind::Estimate(e, interval))
    }
    /// Fit a separate linear model in each group and panel, with optional interval bands.
    #[cfg(feature = "stats")]
    pub fn regression(self, ci: Option<crate::Bootstrap>) -> Chart<Grid> {
        self.build(Kind::Regression(ci))
    }
    fn build(self, kind: Kind) -> Chart<Grid> {
        if self.columns == 0 {
            return grid(0).fail(Error::ZeroColumns);
        }
        let mut indices = vec![Vec::new(); self.by.names.len()];
        for (i, key) in self.by.codes.into_iter().enumerate() {
            indices[key].push(i);
        }
        let cols = self.columns.min(indices.len()).max(1);
        let rows = indices.len().div_ceil(cols).max(1);
        let mut g = grid(cols)
            .size(420 * cols as u32, 315 * rows as u32)
            .align();
        for (ix, name) in indices.into_iter().zip(self.by.names) {
            g = g.panel(self.table.build(ix, kind).title(name));
        }
        g
    }
}

#[cfg(feature = "stats")]
fn aggregate(
    points: Vec<Point>,
    estimator: crate::Estimator,
    interval: crate::Interval,
) -> Result<(layers::Layer, layers::Layer)> {
    let mut p = crate::stats::finite_pairs(&points)?;
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut centers = Vec::new();
    let mut bounds = Vec::new();
    for g in p.chunk_by(|a, b| a.0 == b.0) {
        let x = g[0].0;
        let values: Vec<_> = g.iter().map(|p| p.1).collect();
        let s = crate::stats::estimate(&values, estimator, interval)?;
        centers.push((x, s.value));
        bounds.push((x, s.low, s.high));
    }
    Ok((layers::band(bounds)?, layers::line(centers, None)?))
}
