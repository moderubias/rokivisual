use crate::{Chart, chart};
use rokivisual_core::*;
use rokivisual_plot::{self as marks, Bar, BarMode};

/// Draw one vertical bar per category in input order.
pub fn bars<K>(labels: impl IntoIterator<Item: ToString>, values: impl Column<K>) -> Chart {
    categorical(labels, values, false)
}
/// Draw horizontal bars with the first category at the top.
pub fn barh<K>(labels: impl IntoIterator<Item: ToString>, values: impl Column<K>) -> Chart {
    categorical(labels, values, true)
}
fn categorical<K>(
    labels: impl IntoIterator<Item: ToString>,
    values: impl Column<K>,
    horizontal: bool,
) -> Chart {
    let names: Vec<_> = labels.into_iter().map(|s| s.to_string()).collect();
    let layer = (0..names.len(), values).points().and_then(|points| {
        marks::bars(
            points
                .into_iter()
                .map(|(x, y)| Bar::centered(x, 0.72, 0., y))
                .collect(),
            horizontal,
        )
    });
    categories(chart().try_layer(layer), names, horizontal)
}
pub(crate) fn categories(mut c: Chart, names: Vec<String>, horizontal: bool) -> Chart {
    let ticks = names.into_iter().enumerate();
    if horizontal {
        c.body.y.inverted = true;
        c.body.y.padding = 0.025;
        c.y_ticks(ticks).grid_lines(GridLines::X)
    } else {
        c.x_ticks(ticks)
    }
}

/// Place bars side by side for each category, with one legend entry per group.
pub fn grouped_bars<K>(
    names: impl IntoIterator<Item: ToString>,
    groups: impl IntoIterator<Item = (impl ToString, impl Column<K>)>,
) -> Chart {
    bar_groups(names, groups, BarMode::Grouped, false)
}
/// Stack series on independent positive and negative baselines.
pub fn stacked_bars<K>(
    names: impl IntoIterator<Item: ToString>,
    groups: impl IntoIterator<Item = (impl ToString, impl Column<K>)>,
) -> Chart {
    bar_groups(names, groups, BarMode::Stacked, false)
}
/// Select grouped, stacked or percentage layout and the bar orientation.
pub fn bar_groups<K>(
    names: impl IntoIterator<Item: ToString>,
    groups: impl IntoIterator<Item = (impl ToString, impl Column<K>)>,
    mode: BarMode,
    horizontal: bool,
) -> Chart {
    let names: Vec<_> = names.into_iter().map(|s| s.to_string()).collect();
    let groups = groups
        .into_iter()
        .map(|(name, data)| Ok((name.to_string(), values(data)?)))
        .collect::<Result<_>>();
    let layers = groups.and_then(|groups| marks::grouped(names.len(), groups, mode, horizontal));
    let mut c = categories(chart(), names, horizontal);
    match layers {
        Ok(layers) => c.body.layers = layers,
        Err(e) => return c.fail(e),
    }
    if mode == BarMode::Percent {
        c = if horizontal {
            c.x_format(Format::Percent(0))
        } else {
            c.y_format(Format::Percent(0))
        };
    }
    c
}
impl Chart {
    /// Bars with arbitrary numeric centers and a width in x units.
    pub fn bars<X, Y>(self, x: impl Column<X>, y: impl Column<Y>, width: f64) -> Self {
        self.try_layer((x, y).points().and_then(|p| {
            marks::bars(
                p.into_iter()
                    .map(|(x, y)| Bar::centered(x, width, 0., y))
                    .collect(),
                false,
            )
        }))
    }
    /// Draw explicit bar intervals, including floating bars and per-bar colors.
    pub fn rectangles(self, rects: impl IntoIterator<Item = Bar>, horizontal: bool) -> Self {
        self.try_layer(marks::bars(rects.into_iter().collect(), horizontal))
    }
}

/// Stack series pointwise, using separate positive and negative baselines.
pub fn stackplot<X, K>(
    x: impl Column<X>,
    groups: impl IntoIterator<Item = (impl ToString, impl Column<K>)>,
) -> Chart {
    let mut c = chart();
    let xs = match values(x) {
        Ok(v) => v,
        Err(e) => return c.fail(e),
    };
    let mut offsets = vec![[0., 0.]; xs.len()];
    for (name, data) in groups {
        let v = match values(data) {
            Ok(v) => v,
            Err(e) => return c.fail(e),
        };
        if let Err(e) = check_len(xs.len(), v.len(), "stack values") {
            return c.fail(e);
        }
        let mut points = Vec::new();
        for ((&x, y), offset) in xs.iter().zip(v).zip(&mut offsets) {
            if !y.is_finite() {
                return c.fail(Error::invalid("nonfinite stack value"));
            }
            let n = usize::from(y < 0.);
            points.push((x, offset[n], offset[n] + y));
            offset[n] += y;
        }
        c = c
            .try_layer(marks::band(points))
            .opacity(0.9)
            .label(name.to_string());
    }
    c
}

/// Count categories in first-appearance order.
pub fn countplot(labels: impl IntoIterator<Item: ToString>) -> Chart {
    let mut ids = std::collections::BTreeMap::new();
    let mut names = Vec::new();
    let mut counts = Vec::new();
    for label in labels {
        let name = label.to_string();
        let i = *ids.entry(name.clone()).or_insert_with(|| {
            let i = names.len();
            names.push(name);
            counts.push(0usize);
            i
        });
        counts[i] += 1;
    }
    bars(names, counts)
}

/// Horizontal intervals. Start and end are numeric, calendar or UTC coordinates.
pub fn timeline<S: ToString, N: Number>(events: impl IntoIterator<Item = (S, N, N)>) -> Chart {
    let mut names = Vec::new();
    let mut rects = Vec::new();
    for (i, (s, a, b)) in events.into_iter().enumerate() {
        let (a, b) = (a.to_f64(), b.to_f64());
        if !a.is_finite() || !b.is_finite() || a >= b {
            return chart().fail(Error::invalid(format!("invalid interval at index {i}")));
        }
        names.push(s.to_string());
        rects.push(Bar::centered(i as f64, 0.64, a, b));
    }
    categories(chart().rectangles(rects, true), names, true)
}

/// Running total. Positive and negative deltas use the corresponding theme colors.
pub fn waterfall<K>(labels: impl IntoIterator<Item: ToString>, deltas: impl Column<K>) -> Chart {
    let labels: Vec<_> = labels.into_iter().map(|s| s.to_string()).collect();
    let data = match (0..labels.len(), deltas).points() {
        Ok(v) => v,
        Err(e) => return chart().fail(e),
    };
    let mut sum = 0.;
    let mut b = marks::Bounds::empty();
    let mut changes = Vec::new();
    for (x, delta) in data {
        let start = sum;
        sum += delta;
        if !sum.is_finite() {
            return chart().fail(Error::InvalidRange);
        }
        b.include((x - 0.36, start));
        b.include((x + 0.36, sum));
        changes.push((x, start, sum));
    }
    if changes.is_empty() {
        return chart().fail(Error::Empty);
    }
    let layer = marks::Layer::new(b, move |area| {
        for &(x, a, b) in &changes {
            let fill = if b >= a {
                area.theme.positive
            } else {
                area.theme.negative
            };
            area.rect(
                (x - 0.36, a),
                (x + 0.36, b),
                Paint::fill(fill).opacity(area.style.opacity),
            );
            area.canvas
                .tooltip(format!("Δ {}   Σ {}", label(b - a, 1.), label(b, 1.)));
            if x > 0. {
                area.line(
                    (x - 0.64, a),
                    (x - 0.36, a),
                    Paint::stroke(area.theme.axis, 1.2).dash(Dash::Dotted),
                );
            }
            if area.style.value_labels {
                let p = area.project((x, (a + b) * 0.5));
                area.canvas.label(
                    (p.0, p.1 + 4.),
                    label(b - a, 1.),
                    Anchor::Middle,
                    fill.contrast(),
                    area.theme.font_size,
                );
            }
        }
        Ok(())
    })
    .key(marks::Key::Patch);
    categories(chart().layer(layer), labels, false)
}

/// An outline of pre-binned values, with one more edge than height.
pub fn stairs<K, L>(heights: impl Column<K>, edges: impl Column<L>) -> Chart {
    let layer = values(heights).and_then(|v| {
        if v.is_empty() {
            return Err(Error::Empty);
        }
        let edges = values(edges)?;
        check_len(v.len() + 1, edges.len(), "stair edges")?;
        if edges.iter().any(|e| !e.is_finite()) || edges.windows(2).any(|p| p[1] <= p[0]) {
            return Err(Error::invalid("stair edges must be increasing"));
        }
        let mut points = vec![(edges[0], 0.)];
        for (i, y) in v.into_iter().enumerate() {
            points.extend([(edges[i], y), (edges[i + 1], y)]);
        }
        points.push((edges[edges.len() - 1], 0.));
        marks::line(points, None)
    });
    chart().try_layer(layer)
}
