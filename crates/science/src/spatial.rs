use crate::{Field, Mesh, Point3, field::normalize};
use rokivisual_core::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark3 {
    Line,
    Points,
    Stems,
    Bars,
}
#[derive(Clone, Debug)]
enum Primitive {
    Face {
        vertices: Vec<Point3>,
        value: f64,
        shade: f64,
    },
    Segment {
        a: Point3,
        b: Point3,
        arrow: bool,
    },
    Point(Point3),
}
impl Primitive {
    fn visit(&self, mut f: impl FnMut(Point3)) {
        match self {
            Self::Face { vertices, .. } => vertices.iter().copied().for_each(f),
            Self::Segment { a, b, .. } => {
                f(*a);
                f(*b);
            }
            Self::Point(p) => f(*p),
        }
    }
}

/// Orthographic 3D scene. Axes are normalized independently and then scaled
/// by `aspect`. A painter's algorithm orders faces by their mean camera depth.
#[derive(Clone)]
pub struct Spatial {
    primitives: Vec<Primitive>,
    pub azimuth: f64,
    pub elevation: f64,
    pub aspect: Point3,
    pub palette: Option<Palette>,
    pub color: Option<Color>,
    pub edge: Option<Color>,
    pub width: f64,
    pub marker: Marker,
    pub radius: f64,
    pub opacity: f64,
    pub axes: bool,
    pub labels: [String; 3],
    pub colorbar: bool,
    pub error: Option<Error>,
}
impl Default for Spatial {
    fn default() -> Self {
        Self {
            primitives: Vec::new(),
            azimuth: 35.,
            elevation: 27.,
            aspect: (1., 1., 0.72),
            palette: None,
            color: None,
            edge: None,
            width: 1.55,
            marker: Marker::Circle,
            radius: 3.3,
            opacity: 1.,
            axes: true,
            labels: ["x".into(), "y".into(), "z".into()],
            colorbar: false,
            error: None,
        }
    }
}
fn valid(p: Point3) -> bool {
    p.0.is_finite() && p.1.is_finite() && p.2.is_finite()
}

impl Spatial {
    pub fn from_mesh(mesh: &Mesh, wire: bool) -> Self {
        let mut scene = Self::default();
        for tri in mesh.triangles() {
            if wire {
                for i in 0..3 {
                    scene.segment(tri[i], tri[(i + 1) % 3], false);
                }
            } else {
                let value = tri.iter().map(|p| p.2 / 3.).sum();
                scene.primitives.push(Primitive::Face {
                    vertices: tri.to_vec(),
                    value,
                    shade: 0.,
                });
            }
        }
        scene
    }
    pub fn wireframe(field: &Field) -> Self {
        let mut scene = Self::default();
        let (nx, ny) = field.shape();
        let vertex = |i: usize, j: usize| (field.x[i], field.y[j], field.z[i + j * nx]);
        for j in 0..ny {
            for i in 0..nx {
                let a = vertex(i, j);
                if i + 1 < nx {
                    scene.segment(a, vertex(i + 1, j), false);
                }
                if j + 1 < ny {
                    scene.segment(a, vertex(i, j + 1), false);
                }
            }
        }
        scene
    }
    pub fn segment(&mut self, a: Point3, b: Point3, arrow: bool) {
        if valid(a) && valid(b) {
            self.primitives.push(Primitive::Segment { a, b, arrow });
        }
    }
    pub fn add(&mut self, values: impl IntoIterator<Item = Point3>, kind: Mark3) {
        let mut prev = None;
        for p in values {
            if !valid(p) {
                prev = None;
                continue;
            }
            let (x, y, z) = p;
            match kind {
                Mark3::Line => {
                    if let Some(a) = prev {
                        self.segment(a, p, false);
                    }
                }
                Mark3::Points => self.primitives.push(Primitive::Point(p)),
                Mark3::Stems => {
                    self.segment((x, y, 0.), p, false);
                    self.primitives.push(Primitive::Point(p));
                }
                Mark3::Bars => self.block(
                    (x - 0.35, y - 0.35, z.min(0.)),
                    (x + 0.35, y + 0.35, z.max(0.)),
                    z,
                    [true; 6],
                ),
            }
            prev = Some(p);
        }
    }
    /// Unit cubes with hidden internal faces removed.
    pub fn voxels(cells: impl IntoIterator<Item = (i32, i32, i32)>) -> Self {
        let mut scene = Self::default();
        let cells: BTreeSet<_> = cells
            .into_iter()
            .map(|(x, y, z)| (x as i64, y as i64, z as i64))
            .collect();
        for &(x, y, z) in &cells {
            let show = [
                (0, 0, -1),
                (0, 0, 1),
                (-1, 0, 0),
                (1, 0, 0),
                (0, -1, 0),
                (0, 1, 0),
            ]
            .map(|(i, j, k)| !cells.contains(&(x + i, y + j, z + k)));
            scene.block(
                (x as f64, y as f64, z as f64),
                ((x + 1) as f64, (y + 1) as f64, (z + 1) as f64),
                z as f64 + 0.5,
                show,
            );
        }
        scene
    }
    fn block(&mut self, lo: Point3, hi: Point3, value: f64, show: [bool; 6]) {
        let (a, b, c) = lo;
        let (x, y, z) = hi;
        let v = [
            (a, b, c),
            (x, b, c),
            (x, y, c),
            (a, y, c),
            (a, b, z),
            (x, b, z),
            (x, y, z),
            (a, y, z),
        ];
        let faces = [
            [0, 1, 2, 3],
            [4, 5, 6, 7],
            [0, 3, 7, 4],
            [1, 2, 6, 5],
            [0, 1, 5, 4],
            [3, 2, 6, 7],
        ];
        for (i, face) in faces.iter().enumerate() {
            if show[i] {
                self.primitives.push(Primitive::Face {
                    vertices: face.map(|j| v[j]).to_vec(),
                    value,
                    shade: [0.3, 0., 0.24, 0.24, 0.12, 0.12][i],
                });
            }
        }
    }
}

struct Projection {
    ranges: [Domain; 3],
    aspect: Point3,
    rot: [f64; 4],
    origin: Point,
    size: f64,
}
impl Projection {
    fn new(s: &Spatial, r: Rect) -> Result<Self> {
        let mut ranges = [Domain::empty(); 3];
        for primitive in &s.primitives {
            primitive.visit(|(x, y, z)| {
                ranges[0].include(x);
                ranges[1].include(y);
                ranges[2].include(z);
            });
        }
        if ranges[0].is_empty() {
            return Err(Error::Empty);
        }
        if ranges.iter().any(|d| !d.span().is_finite()) {
            return Err(Error::InvalidRange);
        }
        if !valid(s.aspect)
            || s.aspect.0.min(s.aspect.1).min(s.aspect.2) <= 0.
            || !s.azimuth.is_finite()
            || !s.elevation.is_finite()
        {
            return Err(Error::invalid("invalid 3D aspect or camera angle"));
        }
        let (s1, c1) = s.azimuth.to_radians().sin_cos();
        let (s2, c2) = s.elevation.to_radians().sin_cos();
        let width = c1.abs() * s.aspect.0 + s1.abs() * s.aspect.1;
        let height =
            (s1.abs() * s.aspect.0 + c1.abs() * s.aspect.1) * s2.abs() + c2.abs() * s.aspect.2;
        let size = (r.w / width).min(r.h / height);
        Ok(Self {
            ranges,
            aspect: s.aspect,
            rot: [s1, c1, s2, c2],
            origin: r.center(),
            size,
        })
    }
    fn project(&self, (x, y, z): Point3) -> (Point, f64) {
        self.unit((
            normalize(self.ranges[0], x),
            normalize(self.ranges[1], y),
            normalize(self.ranges[2], z),
        ))
    }
    fn unit(&self, (x, y, z): Point3) -> (Point, f64) {
        let (x, y, z) = (
            (x - 0.5) * self.aspect.0,
            (y - 0.5) * self.aspect.1,
            (z - 0.5) * self.aspect.2,
        );
        let [sa, ca, se, ce] = self.rot;
        let d = x * sa + y * ca;
        let p = (
            self.origin.0 + (x * ca - y * sa) * self.size,
            self.origin.1 - (z * ce + d * se) * self.size,
        );
        (p, z * se - d * ce)
    }
    fn draw_axes(&self, c: &mut Canvas, t: &Theme, labels: &[String; 3]) -> Result<()> {
        let [sa, ca, _, _] = self.rot;
        let a = if sa >= 0. { 0. } else { 1. };
        let b = if ca >= 0. { 0. } else { 1. };
        let z = if self.rot[2] >= 0. { 0. } else { 1. };
        let pt = |p| self.unit(p).0;
        for i in 0..=4 {
            let f = i as f64 / 4.;
            for (p, q) in [
                ((f, 0., z), (f, 1., z)),
                ((0., f, z), (1., f, z)),
                ((1. - a, 0., f), (1. - a, 1., f)),
                ((0., 1. - b, f), (1., 1. - b, f)),
            ] {
                c.line(pt(p), pt(q), Paint::stroke(t.grid, 1.));
            }
        }
        let fs = t.font_size;
        let axes = [
            ((0., b, z), (1., b, z)),
            ((a, 0., z), (a, 1., z)),
            ((a, 1. - b, 0.), (a, 1. - b, 1.)),
        ];
        for (j, (start, end)) in axes.into_iter().enumerate() {
            let (p, q) = (pt(start), pt(end));
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            let len = dx.hypot(dy);
            if len < fs * 2. {
                continue;
            }
            c.line(p, q, Paint::stroke(t.axis, 1.2));
            let sign = if (p.0 - self.origin.0) * (-dy) + (p.1 - self.origin.1) * dx < 0. {
                -1.
            } else {
                1.
            };
            let offset = |f: f64, d: f64| {
                (
                    p.0 + f * dx - dy * sign * d / len,
                    p.1 + f * dy + dx * sign * d / len + fs * 0.33,
                )
            };
            let domain = self.ranges[j];
            let mut margin = fs * 3.;
            let ticks = if domain.span() == 0. {
                vec![(0.5, label(domain.lo, 1.))]
            } else {
                let axis = Axis::new().range(domain.lo..=domain.hi);
                axis.locate(
                    axis.mapping(domain)?,
                    if j == 2 {
                        4
                    } else {
                        ((len / (fs * 4.5)) as usize).clamp(2, 4)
                    },
                )?
            };
            for (f, num) in ticks {
                if (j == 1 && (f - a).abs() * len < fs * 1.6)
                    || (j == 2 && (f - z).abs() * len < fs)
                {
                    continue;
                }
                let (d, anchor) = if j == 2 {
                    margin = margin.max(fs * 1.7 + text_width(&num, fs * 0.9));
                    (
                        fs * 0.75,
                        if dy * sign > 0. {
                            Anchor::End
                        } else {
                            Anchor::Start
                        },
                    )
                } else {
                    (fs * 1.35, Anchor::Middle)
                };
                c.label(offset(f, d), num, anchor, t.muted, fs * 0.9);
            }
            c.text(
                Text::new(offset(0.5, margin), &labels[j], t.ink, fs)
                    .rotate(if j == 2 { -90. } else { 0. })
                    .anchor(Anchor::Middle)
                    .bold(),
            );
        }
        Ok(())
    }
}

impl Draw for Spatial {
    fn draw(&self, c: &mut Canvas, mut rect: Rect, t: &Theme, _: Shared) -> Result<()> {
        if let Some(e) = &self.error {
            return Err(e.clone());
        }
        let palette = self.palette.as_ref().unwrap_or(&t.colormap);
        palette.validate()?;
        let fs = t.font_size;
        if self.colorbar {
            rect.w -= fs * 7.;
        }
        let r = if self.axes {
            rect.inset(fs * 4.4, fs * 3.)
        } else {
            rect.inset(12., 12.)
        };
        r.require(42., 42.)?;
        let proj = Projection::new(self, r)?;
        if self.axes {
            proj.draw_axes(c, t, &self.labels)?;
        }
        let mut sorted: Vec<_> = self
            .primitives
            .iter()
            .map(|shape| {
                let (mut depth, mut n) = (0., 0.);
                shape.visit(|p| {
                    depth += proj.project(p).1;
                    n += 1.;
                });
                (depth / n, shape)
            })
            .collect();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
        let z = proj.ranges[2];
        let color = |v| {
            self.color
                .unwrap_or_else(|| palette.sample(normalize(z, v)))
        };
        for (_, shape) in sorted {
            match shape {
                Primitive::Face {
                    vertices,
                    value,
                    shade,
                } => {
                    let fill = color(*value).mix(Color::BLACK, *shade);
                    let edge = self.edge.unwrap_or(fill);
                    let width = if self.edge.is_some() {
                        self.width
                    } else {
                        0.45
                    };
                    c.polygon(
                        vertices.iter().map(|&p| proj.project(p).0).collect(),
                        Paint::fill(fill).edge(edge, width).opacity(self.opacity),
                    );
                }
                Primitive::Segment { a, b, arrow } => {
                    let paint = Paint::stroke(color(a.2 * 0.5 + b.2 * 0.5), self.width)
                        .opacity(self.opacity);
                    let (p, q) = (proj.project(*a).0, proj.project(*b).0);
                    if *arrow {
                        c.arrow(p, q, paint, self.radius * 1.6);
                    } else {
                        c.line(p, q, paint);
                    }
                }
                Primitive::Point(p) => {
                    c.symbol(
                        proj.project(*p).0,
                        self.marker,
                        self.radius,
                        Paint::fill(color(p.2)).opacity(self.opacity),
                    );
                    c.tooltip(format!(
                        "{}, {}, {}",
                        label(p.0, 1.),
                        label(p.1, 1.),
                        label(p.2, 1.)
                    ));
                }
            }
        }
        if self.colorbar {
            rokivisual_plot::Colorbar::new(palette.clone(), z.lo, z.hi).draw(
                c,
                Rect::new(rect.right(), r.y, fs, r.h),
                t,
            )?;
        }
        Ok(())
    }
}

impl Spatial {
    /// Join two parametrized 3D curves using quadrilateral faces.
    pub fn ribbon(&mut self, lower: &[Point3], upper: &[Point3]) -> Result<()> {
        check_len(lower.len(), upper.len(), "upper ribbon points")?;
        if lower.len() < 2 {
            return Err(Error::Empty);
        }
        for (a, b) in lower.windows(2).zip(upper.windows(2)) {
            let corners = [a[0], a[1], b[1], b[0]];
            if !corners.iter().copied().all(valid) {
                continue;
            }
            let value = corners.iter().map(|p| p.2 / 4.).sum();
            self.primitives.push(Primitive::Face {
                vertices: corners.into(),
                value,
                shade: 0.,
            });
        }
        Ok(())
    }
}
