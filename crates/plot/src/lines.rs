use crate::{Bounds, Key, Layer, PlotArea};
use rokivisual_core::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Step {
    #[default]
    After,
    Before,
    Mid,
}

/// Largest-triangle-three-buckets on a single contiguous run. Always
/// preserves the first and last sample and never sorts the input.
pub fn downsample(points: &[Point], limit: usize) -> Result<Vec<Point>> {
    if limit < 3 {
        return Err(Error::invalid("downsampling needs at least 3 points"));
    }
    if points.len() <= limit {
        return Ok(points.to_vec());
    }
    let mut out = Vec::with_capacity(limit);
    out.push(points[0]);
    let stride = (points.len() - 2) as f64 / (limit - 2) as f64;
    let boundary = |i: usize| ((i as f64 * stride) as usize + 1).min(points.len() - 1);
    let mut a = points[0];
    for i in 0..limit - 2 {
        let start = boundary(i + 1);
        let end = if i + 3 == limit {
            points.len()
        } else {
            boundary(i + 2)
        };
        let next = &points[start..end];
        let (sx, sy) = next.iter().fold((0., 0.), |(x, y), p| (x + p.0, y + p.1));
        let c = (sx / next.len() as f64, sy / next.len() as f64);
        let mut best = points[boundary(i)];
        let mut area = -1.;
        for &p in &points[boundary(i)..start] {
            let triangle = ((a.0 - c.0) * (p.1 - a.1) - (a.0 - p.0) * (c.1 - a.1)).abs();
            if triangle > area {
                area = triangle;
                best = p;
            }
        }
        out.push(best);
        a = best;
    }
    out.push(points[points.len() - 1]);
    Ok(out)
}

fn point(
    area: &mut PlotArea<'_>,
    p: Point,
    marker: Marker,
    radius: f64,
    color: Color,
    tip: Option<&str>,
) {
    let px = area.project(p);
    if !area.rect.contains(px) {
        return;
    }
    let (stroke, width) = area
        .style
        .marker_edge
        .unwrap_or((area.theme.panel, (radius * 0.28).min(1.4)));
    let paint = Paint::fill(color)
        .edge(stroke, width)
        .opacity(area.style.opacity);
    if marker != Marker::None {
        area.canvas.symbol(px, marker, radius, paint);
        if let Some(text) = tip {
            area.canvas.tooltip(text);
        } else {
            area.canvas
                .tooltip(format!("{}, {}", label(p.0, 1.), label(p.1, 1.)));
        }
    }
    if area.style.value_labels {
        area.canvas.label(
            (px.0, px.1 - radius - 4.),
            label(p.1, 1.),
            Anchor::Middle,
            area.theme.ink,
            area.theme.font_size,
        );
    }
}

// Keep one neighbor on each side so a segment crossing a window with no
// sample inside still appears. Nonmonotone parametric paths retain their order.
fn visible(points: &[Point], order: i8, map: Mapping) -> &[Point] {
    if order == 0 {
        return points;
    }
    let (a, b) = map.bounds();
    let (lo, hi) = (a.min(b), a.max(b));
    let (left, right) = if order > 0 {
        (
            points.partition_point(|p| p.0 < lo),
            points.partition_point(|p| p.0 <= hi),
        )
    } else {
        (
            points.partition_point(|p| p.0 > hi),
            points.partition_point(|p| p.0 >= lo),
        )
    };
    &points[left.saturating_sub(1)..(right + 1).min(points.len())]
}

pub fn line(points: Vec<Point>, step: Option<Step>) -> Result<Layer> {
    let bounds = Bounds::points(&points)?;
    let order = if points.windows(2).all(|p| p[0].0 <= p[1].0) {
        1
    } else if points.windows(2).all(|p| p[0].0 >= p[1].0) {
        -1
    } else {
        0
    };
    Ok(Layer::new(bounds, move |area| {
        let points = visible(&points, order, area.x);
        let (sx, sy) = (area.x.scale, area.y.scale);
        let valid = |(x, y): &Point| sx.map(*x).is_finite() && sy.map(*y).is_finite();
        let style = area.style;
        let mut parts = Vec::new();
        let mut markers = Vec::new();
        for run in points.split(|p| !valid(p)).filter(|r| !r.is_empty()) {
            let sampled;
            let run = if let Some(limit) = style.max_points
                && run.len() > limit
            {
                sampled = downsample(run, limit)?;
                &sampled[..]
            } else {
                run
            };
            let mut path = Vec::with_capacity(run.len());
            for &p in run {
                let px = area.project(p);
                if let Some(&(x0, y0)) = path.last()
                    && let Some(where_) = step
                {
                    match where_ {
                        Step::After => path.push((px.0, y0)),
                        Step::Before => path.push((x0, px.1)),
                        Step::Mid => {
                            path.push(((x0 + px.0) * 0.5, y0));
                            path.push(((x0 + px.0) * 0.5, px.1));
                        }
                    }
                }
                path.push(px);
            }
            if run.len() > 1 {
                let dense = run.len() as f64 > (3. * area.rect.w).max(2048.);
                let automatic = if dense
                    && step.is_none()
                    && style.max_points.is_none()
                    && style.marker.is_none()
                    && !style.value_labels
                {
                    0.1
                } else {
                    0.
                };
                crate::simplify::simplify(&mut path, style.tolerance.unwrap_or(automatic));
                parts.push(path);
            }
            if run.len() == 1 || style.marker.is_some() || style.value_labels {
                for &p in run {
                    let marker = style.marker.unwrap_or(if run.len() == 1 {
                        Marker::Circle
                    } else {
                        Marker::None
                    });
                    markers.push((p, marker));
                }
            }
        }
        if !parts.is_empty() {
            area.canvas.path(parts, false, style.stroke());
        }
        for (p, marker) in markers {
            point(area, p, marker, style.marker_size, style.fill, None);
        }
        Ok(())
    }))
}

pub fn scatter(
    points: Vec<Point>,
    sizes: Option<Vec<f64>>,
    colors: Option<Vec<Color>>,
) -> Result<Layer> {
    scatter_labeled(points, sizes, colors, None)
}
/// Independent marker radii, colors and hover text indexed by observation.
pub fn scatter_labeled(
    points: Vec<Point>,
    sizes: Option<Vec<f64>>,
    colors: Option<Vec<Color>>,
    tips: Option<Vec<String>>,
) -> Result<Layer> {
    let bounds = Bounds::points(&points)?;
    if let Some(t) = &tips {
        check_len(points.len(), t.len(), "tooltips")?;
    }
    if let Some(s) = &sizes {
        check_len(points.len(), s.len(), "marker sizes")?;
        if s.iter().any(|&v| v < 0. || !v.is_finite()) {
            return Err(Error::invalid("invalid marker size"));
        }
    }
    if let Some(c) = &colors {
        check_len(points.len(), c.len(), "marker colors")?;
    }
    Ok(Layer::new(bounds, move |area| {
        let style = area.style;
        for (i, &p) in points.iter().enumerate() {
            let r = sizes.as_ref().map_or(style.marker_size, |s| s[i]);
            if r > 0. {
                point(
                    area,
                    p,
                    style.marker.unwrap_or(Marker::Circle),
                    r,
                    colors.as_ref().map_or(style.fill, |c| c[i]),
                    tips.as_ref().map(|t| t[i].as_str()),
                );
            }
        }
        Ok(())
    })
    .key(Key::Dot))
}

pub fn stems(points: Vec<Point>, base: f64) -> Result<Layer> {
    if !base.is_finite() {
        return Err(Error::InvalidRange);
    }
    let mut bounds = Bounds::points(&points)?;
    bounds.y.include(base);
    Ok(Layer::new(bounds, move |area| {
        let style = area.style;
        for &p in &points {
            if !p.0.is_finite() || !p.1.is_finite() {
                continue;
            }
            area.line((p.0, base), p, style.stroke());
            point(
                area,
                p,
                style.marker.unwrap_or(Marker::Circle),
                style.marker_size,
                style.fill,
                None,
            );
        }
        Ok(())
    })
    .key(Key::Dot))
}

pub fn band(points: Vec<(f64, f64, f64)>) -> Result<Layer> {
    let valid = |(x, a, b): &(f64, f64, f64)| x.is_finite() && a.is_finite() && b.is_finite();
    let mut bounds = Bounds::empty();
    for &(x, a, b) in points.iter().filter(|p| valid(p)) {
        bounds.include((x, a));
        bounds.include((x, b));
    }
    if bounds.x.is_empty() {
        return Err(Error::Empty);
    }
    Ok(Layer::new(bounds, move |area| {
        for run in points.split(|p| !valid(p)).filter(|p| !p.is_empty()) {
            let path = run
                .iter()
                .map(|&(x, a, _)| (x, a))
                .chain(run.iter().rev().map(|&(x, _, b)| (x, b)));
            area.polygon(path, area.style.patch());
        }
        Ok(())
    })
    .key(Key::Patch)
    .opacity(0.23)
    .z_index(-1))
}

/// Low, high coordinate endpoints and an optional central marker. Works on
/// both axes, including asymmetric intervals.
pub fn intervals(points: Vec<(f64, f64, f64, f64)>, horizontal: bool) -> Result<Layer> {
    let xy = move |x, y| if horizontal { (y, x) } else { (x, y) };
    let valid = |(x, y, lo, hi): &(f64, f64, f64, f64)| {
        x.is_finite() && y.is_finite() && lo.is_finite() && hi.is_finite()
    };
    let mut bounds = Bounds::empty();
    for &(x, y, lo, hi) in points.iter().filter(|p| valid(p)) {
        if lo > hi {
            return Err(Error::invalid("lower error limit exceeds upper limit"));
        }
        for v in [y, lo, hi] {
            bounds.include(xy(x, v));
        }
    }
    if bounds.x.is_empty() {
        return Err(Error::Empty);
    }
    Ok(Layer::new(bounds, move |area| {
        let style = area.style;
        let cap = style.marker_size * 1.35;
        let (dx, dy) = if horizontal { (0., cap) } else { (cap, 0.) };
        for &(x, y, lo, hi) in points.iter().filter(|p| valid(p)) {
            let a = area.project(xy(x, lo));
            let b = area.project(xy(x, hi));
            area.canvas.line(a, b, style.stroke());
            for (px, py) in [a, b] {
                area.canvas
                    .line((px - dx, py - dy), (px + dx, py + dy), style.stroke());
            }
            point(
                area,
                xy(x, y),
                style.marker.unwrap_or(Marker::Circle),
                style.marker_size,
                style.fill,
                None,
            );
        }
        Ok(())
    })
    .key(Key::Dot))
}

pub fn events(groups: Vec<Vec<f64>>, length: f64) -> Result<Layer> {
    if !length.is_finite() || length <= 0. {
        return Err(Error::invalid("event length must be positive"));
    }
    let mut b = Bounds::empty();
    for (i, g) in groups.iter().enumerate() {
        for &x in g {
            b.include((x, i as f64 - length / 2.));
            b.include((x, i as f64 + length / 2.));
        }
    }
    if b.x.is_empty() {
        return Err(Error::Empty);
    }
    Ok(Layer::new(b, move |area| {
        for (i, g) in groups.iter().enumerate() {
            for &x in g.iter().filter(|v| v.is_finite()) {
                area.line(
                    (x, i as f64 - length / 2.),
                    (x, i as f64 + length / 2.),
                    area.style.stroke(),
                );
            }
        }
        Ok(())
    }))
}
