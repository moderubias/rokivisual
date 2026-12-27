use crate::Chart;
use nodix::core::{Dense, InvalidNode};
use rokivisual_core::*;
use std::collections::BTreeSet;
use std::f64::consts::TAU;

/// Vertex placement policy for a Nodix graph.
#[derive(Clone, Debug, Default)]
pub enum NetworkLayout {
    /// Place nodes in ID order around a circle.
    #[default]
    Circle,
    /// Deterministic force-directed placement for small networks.
    Force(usize),
    /// Arbitrary Cartesian positions, normalized into the panel.
    Positions(Vec<Point>),
}
/// A snapshot of adjacency and display settings for a simple network.
#[derive(Clone, Default)]
pub struct Network {
    nodes: u32,
    arcs: BTreeSet<(u32, u32)>,
    directed: bool,
    layout: NetworkLayout,
    labels: Vec<String>,
    colors: Vec<Color>,
    radius: Option<f64>,
    edge: Option<Color>,
    width: Option<f64>,
    hide_labels: bool,
}

/// Draw a Nodix dense graph including isolated vertices. Parallel arcs are merged.
pub fn network(graph: &impl Dense) -> Chart<Network> {
    Chart::new(Network {
        nodes: graph.node_count(),
        arcs: graph.arcs().collect(),
        ..Default::default()
    })
}
impl Chart<Network> {
    /// Draw arrows from each source toward its targets.
    pub fn directed(mut self) -> Self {
        self.body.directed = true;
        self
    }
    /// Select circular, force-directed or explicit placement.
    pub fn layout(mut self, layout: NetworkLayout) -> Self {
        self.body.layout = layout;
        self
    }
    /// Override numeric IDs with one label per node in ID order.
    pub fn node_labels(mut self, labels: impl IntoIterator<Item: ToString>) -> Self {
        self.body.labels = labels.into_iter().map(|s| s.to_string()).collect();
        self
    }
    /// Enable or suppress node text without affecting hover labels.
    pub fn labels(mut self, on: bool) -> Self {
        self.body.hide_labels = !on;
        self
    }
    /// Supply a color for every node, ordered by ID.
    pub fn node_colors(mut self, colors: impl IntoIterator<Item = impl Into<Color>>) -> Self {
        self.body.colors = colors.into_iter().map(Into::into).collect();
        self
    }
    /// Set a common radius for all nodes in logical pixels.
    pub fn node_radius(mut self, r: f64) -> Self {
        self.body.radius = Some(r);
        self
    }
    /// Override the theme's edge color.
    pub fn edge_color(mut self, c: impl Into<Color>) -> Self {
        self.body.edge = Some(c.into());
        self
    }
    /// Set edge stroke width in logical pixels.
    pub fn edge_width(mut self, px: f64) -> Self {
        self.body.width = Some(px);
        self
    }
}
impl Network {
    fn positions(&self, r: Rect) -> Result<Vec<Point>> {
        let n = self.nodes as usize;
        let mut points: Vec<_> = (0..n)
            .map(|i| {
                let a = TAU * i as f64 / n as f64;
                (a.sin(), a.cos())
            })
            .collect();
        match &self.layout {
            NetworkLayout::Circle => (),
            NetworkLayout::Positions(p) => {
                check_len(n, p.len(), "positions")?;
                if !p.iter().all(|(x, y)| x.is_finite() && y.is_finite()) {
                    return Err(Error::invalid("invalid node positions"));
                }
                points.clone_from(p);
            }
            NetworkLayout::Force(steps) => {
                if *steps == 0 || n.saturating_mul(n).saturating_mul(*steps) > 200_000_000 {
                    return Err(Error::invalid(
                        "force layout expects 1..=200 million pair steps",
                    ));
                }
                let k = 2. / (n as f64).sqrt();
                let mut delta = vec![(0., 0.); n];
                for iter in 0..*steps {
                    delta.fill((0., 0.));
                    let mut pair = |i: usize, j: usize, attract: bool| {
                        let (dx, dy) = (points[i].0 - points[j].0, points[i].1 - points[j].1);
                        let d = dx.hypot(dy).max(0.00001);
                        let factor = if attract { -d / k } else { k * k / (d * d) };
                        delta[i].0 += dx * factor;
                        delta[i].1 += dy * factor;
                        delta[j].0 -= dx * factor;
                        delta[j].1 -= dy * factor;
                    };
                    for i in 0..n {
                        for j in 0..i {
                            pair(i, j, false);
                        }
                    }
                    for &(i, j) in &self.arcs {
                        if i < j || !self.arcs.contains(&(j, i)) {
                            pair(i as usize, j as usize, true);
                        }
                    }
                    let temp = 0.15 * (1. - iter as f64 / *steps as f64);
                    for (p, &(dx, dy)) in points.iter_mut().zip(&delta) {
                        let shift = (temp / dx.hypot(dy)).min(1.);
                        p.0 += dx * shift;
                        p.1 += dy * shift;
                    }
                }
            }
        }
        let (mut dx, mut dy) = (Domain::empty(), Domain::empty());
        for &(x, y) in &points {
            dx.include(x);
            dy.include(y);
        }
        let unit = if dx.span() == 0. && dy.span() == 0. {
            0.
        } else {
            (r.w / dx.span()).min(r.h / dy.span())
        };
        Ok(points
            .into_iter()
            .map(|(x, y)| {
                (
                    r.center().0 + (x - dx.lo - dx.span() / 2.) * unit,
                    r.center().1 - (y - dy.lo - dy.span() / 2.) * unit,
                )
            })
            .collect())
    }
}
impl Draw for Network {
    fn draw(&self, c: &mut Canvas, r: Rect, t: &Theme, _: Shared) -> Result<()> {
        if self.nodes == 0 {
            return Err(Error::Empty);
        }
        let n = self.nodes as usize;
        for &(a, b) in &self.arcs {
            if a.max(b) >= self.nodes {
                return Err(Error::InvalidNode(InvalidNode {
                    node: a.max(b),
                    count: self.nodes,
                }));
            }
        }
        if !self.colors.is_empty() {
            check_len(n, self.colors.len(), "node colors")?;
        }
        if !self.labels.is_empty() {
            check_len(n, self.labels.len(), "node labels")?;
        }
        let size = self
            .radius
            .unwrap_or((r.w.min(r.h) * 0.7 / n as f64).clamp(1.0, 18.));
        if !size.is_finite() || size <= 0. {
            return Err(Error::invalid("node radius must be positive"));
        }
        let inner = r.inset(size * 2. + 6., size * 2. + 6.);
        inner.require(1., 1.)?;
        let pos = self.positions(inner)?;
        let edge = Paint::stroke(self.edge.unwrap_or(t.axis), self.width.unwrap_or(2.));
        for &(a, b) in &self.arcs {
            if !self.directed && a > b && self.arcs.contains(&(b, a)) {
                continue;
            }
            let (x, y) = pos[a as usize];
            let (u, v) = pos[b as usize];
            if a == b {
                c.circle((x, y - size), size * 0.68, edge);
            } else if self.directed {
                let d = (u - x).hypot(v - y).max(0.1);
                c.arrow(
                    (x, y),
                    (u - (u - x) * size / d, v - (v - y) * size / d),
                    edge,
                    7.,
                );
            } else {
                c.line((x, y), (u, v), edge);
            }
            c.tooltip(format!("{a} → {b}"));
        }
        for (i, p) in pos.into_iter().enumerate() {
            let color = self.colors.get(i).copied().unwrap_or(t.ink);
            let name = self.labels.get(i).cloned().unwrap_or_else(|| i.to_string());
            c.circle(p, size, Paint::fill(color));
            c.tooltip(&name);
            if !self.hide_labels && (size > 9. || !self.labels.is_empty()) {
                let inside = text_width(&name, t.font_size) < size * 1.8;
                let (y, fg) = if inside {
                    (p.1 + t.font_size * 0.35, color.contrast())
                } else {
                    (p.1 + size + t.font_size + 2., t.ink)
                };
                c.label((p.0, y), name, Anchor::Middle, fg, t.font_size);
            }
        }
        Ok(())
    }
}
