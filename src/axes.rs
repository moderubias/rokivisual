use crate::Chart;
use rokivisual_core::*;
use rokivisual_plot::{self as marks, Annotation, Bounds, Cartesian, Layer, PlotArea, Step, Style};
use std::ops::RangeInclusive;

/// Start with empty axes for dynamic composition in a loop.
pub fn chart() -> Chart {
    Chart::new(Cartesian::default())
}

/// Plot values, (x, y) pairs, two columns as a tuple, or a borrowed Kernix vector.
pub fn plot<K>(data: impl PlotData<K>) -> Chart {
    chart().plot(data)
}
/// Connect separate x and y columns in their input order. Unequal lengths are an error.
pub fn line<X, Y>(x: impl Column<X>, y: impl Column<Y>) -> Chart {
    chart().line(x, y)
}
/// Draw independent markers at paired coordinates.
pub fn scatter<X, Y>(x: impl Column<X>, y: impl Column<Y>) -> Chart {
    chart().scatter(x, y)
}
/// Draw circles with per-observation radii in logical pixels.
pub fn bubble<X, Y, S>(x: impl Column<X>, y: impl Column<Y>, radius: impl Column<S>) -> Chart {
    chart().bubble(x, y, radius)
}
/// Sample a function at 501 equally spaced positions, including both endpoints.
pub fn curve(domain: RangeInclusive<f64>, f: impl FnMut(f64) -> f64) -> Chart {
    chart().curve(domain, f)
}
/// Draw a staircase with the transition before, after or midway between samples.
pub fn step<X, Y>(x: impl Column<X>, y: impl Column<Y>, position: Step) -> Chart {
    chart().step(x, y, position)
}
/// Connect each point to the zero baseline with a vertical stem.
pub fn stem<X, Y>(x: impl Column<X>, y: impl Column<Y>) -> Chart {
    chart().stem(x, y)
}
/// Fill from a curve to y = 0. Nonfinite coordinates separate contiguous regions.
pub fn area<X, Y>(x: impl Column<X>, y: impl Column<Y>) -> Chart {
    chart().area(x, y)
}
/// Fill between two y columns evaluated at shared x positions.
pub fn fill_between<X, A, B>(
    x: impl Column<X>,
    low: impl Column<A>,
    high: impl Column<B>,
) -> Chart {
    chart().fill_between(x, low, high)
}
/// Draw points with symmetric vertical errors. Supply nonnegative sizes.
pub fn errorbar<X, Y, E>(x: impl Column<X>, y: impl Column<Y>, errors: impl Column<E>) -> Chart {
    chart().errorbar(x, y, errors)
}
/// Draw each group of event times on its own horizontal row.
pub fn eventplot<K>(groups: impl IntoIterator<Item = impl Column<K>>) -> Chart {
    chart().try_layer(
        groups
            .into_iter()
            .map(values)
            .collect::<Result<_>>()
            .and_then(|g| marks::events(g, 0.65)),
    )
}

impl Chart {
    pub(crate) fn fail(mut self, e: Error) -> Self {
        self.body.push(Err(e));
        self
    }
    /// Append a fallible layer, retaining the first construction error until output.
    pub fn try_layer(mut self, layer: Result<Layer>) -> Self {
        self.body.push(layer);
        self
    }
    /// Add a built-in or custom layer sharing this chart's coordinate system.
    pub fn layer(self, layer: Layer) -> Self {
        self.try_layer(Ok(layer))
    }
    /// Compose an arbitrary numeric drawing with the standard layers.
    pub fn custom(
        self,
        bounds: Bounds,
        paint: impl Fn(&mut PlotArea<'_>) -> Result<()> + Send + Sync + 'static,
    ) -> Self {
        self.layer(Layer::new(bounds, paint))
    }
    /// Reuse another chart's layers on these axes, keeping the receiving layout.
    pub fn overlay(mut self, other: Chart) -> Self {
        if let Some(err) = other.body.error {
            return self.fail(err);
        }
        self.body.layers.extend(other.body.layers);
        self
    }

    /// Add a line using the same inputs as the free `plot` function.
    pub fn plot<K>(self, data: impl PlotData<K>) -> Self {
        self.try_layer(data.points().and_then(|p| marks::line(p, None)))
    }
    /// Connect separate x and y columns in their input order. Unequal lengths are an error.
    pub fn line<X, Y>(self, x: impl Column<X>, y: impl Column<Y>) -> Self {
        self.plot((x, y))
    }
    /// Draw independent markers at paired coordinates.
    pub fn scatter<X, Y>(self, x: impl Column<X>, y: impl Column<Y>) -> Self {
        self.try_layer((x, y).points().and_then(|p| marks::scatter(p, None, None)))
    }
    /// Draw circles with per-observation radii in logical pixels.
    pub fn bubble<X, Y, S>(
        self,
        x: impl Column<X>,
        y: impl Column<Y>,
        radius: impl Column<S>,
    ) -> Self {
        self.try_layer(
            (x, y)
                .points()
                .and_then(|p| marks::scatter(p, Some(values(radius)?), None)),
        )
    }
    /// Draw points colored by an explicit list of sRGB colors.
    pub fn colored_scatter<X, Y>(
        self,
        x: impl Column<X>,
        y: impl Column<Y>,
        colors: impl IntoIterator<Item = impl Into<Color>>,
    ) -> Self {
        self.try_layer((x, y).points().and_then(|p| {
            marks::scatter(p, None, Some(colors.into_iter().map(Into::into).collect()))
        }))
    }
    /// Evaluate a function at 501 points, including both endpoints.
    pub fn curve(self, domain: RangeInclusive<f64>, f: impl FnMut(f64) -> f64) -> Self {
        self.sample(domain, 501, f)
    }
    /// Choose the exact number of evenly spaced function evaluations, including endpoints.
    pub fn sample(
        self,
        domain: RangeInclusive<f64>,
        n: usize,
        mut f: impl FnMut(f64) -> f64,
    ) -> Self {
        let (a, b) = domain.into_inner();
        if n < 2 || a >= b || !(b - a).is_finite() {
            return self.fail(Error::InvalidRange);
        }
        self.plot((0..n).map(|i| {
            let x = if i == n - 1 {
                b
            } else {
                a + (b - a) * (i as f64 / (n - 1) as f64)
            };
            (x, f(x))
        }))
    }
    /// Draw a staircase with the transition before, after or midway between samples.
    pub fn step<X, Y>(self, x: impl Column<X>, y: impl Column<Y>, position: Step) -> Self {
        self.try_layer((x, y).points().and_then(|p| marks::line(p, Some(position))))
    }
    /// Connect each point to the zero baseline with a vertical stem.
    pub fn stem<X, Y>(self, x: impl Column<X>, y: impl Column<Y>) -> Self {
        self.try_layer((x, y).points().and_then(|p| marks::stems(p, 0.)))
    }
    /// Fill from a curve to y = 0. Nonfinite coordinates separate contiguous regions.
    pub fn area<X, Y>(self, x: impl Column<X>, y: impl Column<Y>) -> Self {
        self.try_layer(
            (x, y)
                .points()
                .and_then(|p| marks::band(p.into_iter().map(|(x, y)| (x, 0., y)).collect())),
        )
    }
    /// Fill between two y columns evaluated at shared x positions.
    pub fn fill_between<X, A, B>(
        self,
        x: impl Column<X>,
        low: impl Column<A>,
        high: impl Column<B>,
    ) -> Self {
        self.try_layer((x, low).points().and_then(|p| {
            let high = values(high)?;
            check_len(p.len(), high.len(), "upper bounds")?;
            marks::band(
                p.into_iter()
                    .zip(high)
                    .map(|((x, a), b)| (x, a, b))
                    .collect(),
            )
        }))
    }
    /// Symmetric vertical error sizes. For asymmetric bounds use `interval`.
    pub fn errorbar<X, Y, E>(
        self,
        x: impl Column<X>,
        y: impl Column<Y>,
        errors: impl Column<E>,
    ) -> Self {
        self.try_layer((x, y).points().and_then(|p| {
            let e = values(errors)?;
            check_len(p.len(), e.len(), "errors")?;
            marks::intervals(
                p.into_iter()
                    .zip(e)
                    .map(|((x, y), e)| (x, y, y - e, y + e))
                    .collect(),
                false,
            )
        }))
    }
    /// (position, estimate, lower, upper) tuples. Set horizontal for x error bars.
    pub fn interval(
        self,
        points: impl IntoIterator<Item = (f64, f64, f64, f64)>,
        horizontal: bool,
    ) -> Self {
        self.try_layer(marks::intervals(points.into_iter().collect(), horizontal))
    }
    /// Add a horizontal reference without expanding the automatic limits.
    pub fn hline(self, y: impl Number) -> Self {
        self.try_layer(marks::guide(y.to_f64(), false))
    }
    /// Add a vertical reference without expanding the automatic limits.
    pub fn vline(self, x: impl Number) -> Self {
        self.try_layer(marks::guide(x.to_f64(), true))
    }
    /// Highlight a range of y values behind the data.
    pub fn hspan<N: Number>(self, range: RangeInclusive<N>) -> Self {
        self.try_layer(marks::span(
            range.start().to_f64(),
            range.end().to_f64(),
            false,
        ))
    }
    /// Highlight a range of x values behind the data.
    pub fn vspan<N: Number>(self, range: RangeInclusive<N>) -> Self {
        self.try_layer(marks::span(
            range.start().to_f64(),
            range.end().to_f64(),
            true,
        ))
    }
    /// Place a text label above a point in data coordinates.
    pub fn annotate(self, at: (impl Number, impl Number), text: impl Into<String>) -> Self {
        self.annotation(Annotation::new((at.0.to_f64(), at.1.to_f64()), text))
    }
    /// Place a configured label, optionally with an arrow and background.
    pub fn annotation(self, a: Annotation) -> Self {
        self.layer(a.layer())
    }

    fn style_last(mut self, edit: impl FnOnce(&mut Style)) -> Self {
        if let Some(layer) = self.body.layers.last_mut() {
            edit(&mut layer.style);
        } else if self.body.error.is_none() {
            return self.fail(Error::invalid("add a layer before styling it"));
        }
        self
    }
    /// Replace all the style overrides for the last layer.
    pub fn style(self, style: Style) -> Self {
        self.style_last(|s| *s = style)
    }
    /// Include the last layer in the legend. An empty label hides its entry.
    pub fn label(self, text: impl Into<String>) -> Self {
        self.style_last(|s| s.label = text.into())
    }
    /// Set the last layer's primary color. Accepts hex strings, RGB tuples and `Color`.
    pub fn color(self, color: impl Into<Color>) -> Self {
        self.style_last(|s| s.color = Some(color.into()))
    }
    /// Override the fill color of a patch or point independently of the line.
    pub fn fill(self, color: impl Into<Color>) -> Self {
        self.style_last(|s| s.fill = Some(color.into()))
    }
    /// Set stroke width in logical pixels for the last layer.
    pub fn width(self, px: f64) -> Self {
        self.style_last(|s| s.width = Some(px))
    }
    /// Set opacity of the last layer from 0 (invisible) to 1 (opaque).
    pub fn opacity(self, a: f64) -> Self {
        self.style_last(|s| s.opacity = Some(a))
    }
    /// Set the stroke pattern of the last layer.
    pub fn dash(self, dash: Dash) -> Self {
        self.style_last(|s| s.dash = dash)
    }
    /// Choose the last layer's marker, or use `Marker::None` to suppress symbols.
    pub fn marker(self, marker: Marker) -> Self {
        self.style_last(|s| s.marker = Some(marker))
    }
    /// Link the last layer to the previous palette slot and interactive legend toggle.
    pub fn link_previous(self) -> Self {
        self.style_last(|s| s.link_previous = true)
    }
    /// Override the outline color and width of point markers.
    pub fn marker_edge(self, color: impl Into<Color>, px: f64) -> Self {
        self.style_last(|s| s.marker_edge = Some((color.into(), px)))
    }
    /// Set the marker radius in logical pixels.
    pub fn marker_size(self, px: f64) -> Self {
        self.style_last(|s| s.marker_size = Some(px))
    }
    /// Show the numeric value next to each bar or sample.
    pub fn value_labels(self, on: bool) -> Self {
        self.style_last(|s| s.value_labels = on)
    }
    /// Set drawing order. Higher values are painted last, ties retain insertion order.
    pub fn z_index(self, z: i32) -> Self {
        self.style_last(|s| s.z = z)
    }
    /// Map the last layer to the independent right y axis.
    pub fn secondary_y(self) -> Self {
        self.style_last(|s| s.secondary = true)
    }
    /// Maximum geometric deviation in logical pixels. Zero retains all vertices.
    /// Dense plain lines default to 0.1. Markers, steps, and LTTB are exempt.
    pub fn simplify(self, tolerance: f64) -> Self {
        self.style_last(|s| s.tolerance = Some(tolerance))
    }
    /// Limit a line to this many vertices per contiguous run, preserving its full data bounds.
    pub fn downsample(self, limit: usize) -> Self {
        self.style_last(|s| s.max_points = Some(limit))
    }

    /// Set the horizontal axis label.
    pub fn x_label(mut self, text: impl Into<String>) -> Self {
        self.body.x = self.body.x.label(text);
        self
    }
    /// Set the primary vertical axis label.
    pub fn y_label(mut self, text: impl Into<String>) -> Self {
        self.body.y = self.body.y.label(text);
        self
    }
    /// Replace the horizontal axis configuration including previous overrides.
    pub fn x_axis(mut self, a: Axis) -> Self {
        self.body.x = a;
        self
    }
    /// Replace the primary vertical axis configuration including previous overrides.
    pub fn y_axis(mut self, a: Axis) -> Self {
        self.body.y = a;
        self
    }
    /// Configure the scale and ticks of layers marked `secondary_y`.
    pub fn right_axis(mut self, a: Axis) -> Self {
        self.body.right = a;
        self
    }
    /// Fix horizontal limits. Both endpoints are included.
    pub fn x_range<N: Number>(mut self, r: RangeInclusive<N>) -> Self {
        self.body.x = self.body.x.range(r);
        self
    }
    /// Fix vertical limits on the primary axis.
    pub fn y_range<N: Number>(mut self, r: RangeInclusive<N>) -> Self {
        self.body.y = self.body.y.range(r);
        self
    }
    /// Change the horizontal coordinate transform.
    pub fn x_scale(mut self, s: Scale) -> Self {
        self.body.x.scale = s;
        self
    }
    /// Change the primary vertical coordinate transform.
    pub fn y_scale(mut self, s: Scale) -> Self {
        self.body.y.scale = s;
        self
    }
    /// Format x tick labels with a preset or a reusable closure.
    pub fn x_format(mut self, fmt: impl Into<Format>) -> Self {
        self.body.x.format = fmt.into();
        self
    }
    /// Format primary y tick labels with a preset or a reusable closure.
    pub fn y_format(mut self, fmt: impl Into<Format>) -> Self {
        self.body.y.format = fmt.into();
        self
    }
    /// Supply explicit horizontal tick positions and labels.
    pub fn x_ticks<N: Number, S: ToString>(mut self, t: impl IntoIterator<Item = (N, S)>) -> Self {
        self.body.x = self.body.x.ticks(t);
        self
    }
    /// Supply explicit primary y tick positions and labels.
    pub fn y_ticks<N: Number, S: ToString>(mut self, t: impl IntoIterator<Item = (N, S)>) -> Self {
        self.body.y = self.body.y.ticks(t);
        self
    }
    /// Rotate horizontal tick labels by this many degrees.
    pub fn x_rotation(mut self, degrees: f64) -> Self {
        self.body.x.rotation = degrees;
        self
    }
    /// Place or hide the legend for named layers.
    pub fn legend(mut self, position: Legend) -> Self {
        self.body.legend = position;
        self
    }
    /// Choose horizontal, vertical, both or no major grid lines.
    pub fn grid_lines(mut self, grid: GridLines) -> Self {
        self.body.grid = Some(grid);
        self
    }
    /// Override the theme's border around the data viewport.
    pub fn frame(mut self, on: bool) -> Self {
        self.body.frame = Some(on);
        self
    }
    /// Width divided by height of the data viewport.
    pub fn aspect(mut self, ratio: f64) -> Self {
        self.body.aspect = Some(ratio);
        self
    }
    /// Display a calibrated color scale to the right of the axes.
    pub fn colorbar(mut self, bar: marks::Colorbar) -> Self {
        self.body.colorbar = Some(bar);
        self
    }
}

#[cfg(feature = "math")]
impl Chart {
    /// Render a LaTeX math expression as the horizontal axis label.
    pub fn x_math(mut self, formula: impl Into<String>) -> Self {
        self.body.x = self.body.x.math_label(formula);
        self
    }
    /// Render a LaTeX math expression as the primary vertical axis label.
    pub fn y_math(mut self, formula: impl Into<String>) -> Self {
        self.body.y = self.body.y.math_label(formula);
        self
    }
    /// Annotate a data point with LaTeX math. Omit surrounding dollar signs.
    pub fn formula(self, at: (impl Number, impl Number), formula: impl Into<String>) -> Self {
        self.annotation(Annotation::new((at.0.to_f64(), at.1.to_f64()), formula).math(true))
    }
}

/// Draw a line per column of a logical (observation × series) tensor.
pub fn plot_columns<N: Number>(t: &impl kernix::TensorInput<N>) -> Chart {
    let &[rows, cols] = t.dims() else {
        return chart().fail(Error::Rank {
            expected: 2,
            actual: t.dims().len(),
        });
    };
    if rows == 0 || cols == 0 {
        return chart().fail(Error::Empty);
    }
    let mut c = chart();
    for col in 0..cols {
        let column = (0..rows)
            .map(|row| {
                t.get(&[row, col])
                    .map(|v| (row as f64, v.to_f64()))
                    .map_err(Error::Tensor)
            })
            .collect::<Result<_>>();
        c = c.try_layer(column.and_then(|v| marks::line(v, None)));
    }
    c
}

impl Chart {
    /// Set all layer labels in one pass, e.g. after `plot_columns`.
    pub fn labels(mut self, names: impl IntoIterator<Item = impl ToString>) -> Self {
        let names: Vec<_> = names.into_iter().map(|s| s.to_string()).collect();
        if let Err(e) = check_len(self.body.layers.len(), names.len(), "layer labels") {
            return self.fail(e);
        }
        for (layer, name) in self.body.layers.iter_mut().zip(names) {
            layer.style.label = name;
        }
        self
    }
    /// Apply a common edit to all layers already in the chart.
    pub fn map_styles(mut self, mut update: impl FnMut(usize, &mut Style)) -> Self {
        for (i, layer) in self.body.layers.iter_mut().enumerate() {
            update(i, &mut layer.style);
        }
        self
    }
}

/// Color points by a continuous coordinate, with the same scale on the colorbar.
pub fn scatter_map<X, Y, Z>(
    x: impl Column<X>,
    y: impl Column<Y>,
    z: impl Column<Z>,
    palette: Palette,
) -> Chart {
    let build = || {
        let points = (x, y).points()?;
        let z = values(z)?;
        check_len(points.len(), z.len(), "color values")?;
        let mut d = Domain::empty();
        for (&(x, y), &v) in points.iter().zip(&z) {
            if x.is_finite() && y.is_finite() {
                d.include(v);
            }
        }
        if d.is_empty() {
            return Err(Error::Empty);
        }
        let mut keep = Vec::new();
        let mut colors = Vec::new();
        let mut tips = Vec::new();
        for (p, value) in points.into_iter().zip(z) {
            if !value.is_finite() {
                continue;
            }
            keep.push(p);
            let f = if d.span() == 0. {
                0.5
            } else {
                (value - d.lo) / d.span()
            };
            colors.push(palette.sample(f));
            tips.push(format!(
                "{}, {} · {}",
                label(p.0, 1.),
                label(p.1, 1.),
                label(value, 1.)
            ));
        }
        let layer = marks::scatter_labeled(keep, None, Some(colors), Some(tips))?;
        Ok(chart()
            .layer(layer)
            .colorbar(marks::Colorbar::new(palette, d.lo, d.hi)))
    };
    build().unwrap_or_else(|e| chart().fail(e))
}
