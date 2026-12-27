use crate::{Color, Dash, Error, Marker, Result, Scale, Theme};

pub type Point = (f64, f64);

/// A rectangle in top-left screen coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
    pub fn between(a: Point, b: Point) -> Self {
        Self::new(
            a.0.min(b.0),
            a.1.min(b.1),
            (a.0 - b.0).abs(),
            (a.1 - b.1).abs(),
        )
    }
    pub fn right(self) -> f64 {
        self.x + self.w
    }
    pub fn bottom(self) -> f64 {
        self.y + self.h
    }
    pub fn center(self) -> Point {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }
    pub fn inset(self, dx: f64, dy: f64) -> Self {
        Self::new(self.x + dx, self.y + dy, self.w - dx * 2., self.h - dy * 2.)
    }
    pub fn contains(self, (x, y): Point) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }
    pub fn valid(self) -> bool {
        [self.x, self.y, self.w, self.h]
            .iter()
            .all(|v| v.is_finite())
            && self.w >= 0.
            && self.h >= 0.
    }
    pub fn require(self, w: f64, h: f64) -> Result<()> {
        if self.valid() && self.w >= w && self.h >= h {
            Ok(())
        } else {
            Err(Error::TooSmall)
        }
    }
}

/// Stroke and fill for a primitive. Alpha is applied to the entire primitive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub stroke: Color,
    pub fill: Color,
    pub width: f64,
    pub opacity: f64,
    pub dash: Dash,
}
impl Paint {
    pub fn stroke(color: impl Into<Color>, width: f64) -> Self {
        Self {
            stroke: color.into(),
            fill: Color::None,
            width,
            opacity: 1.,
            dash: Dash::Solid,
        }
    }
    pub fn fill(color: impl Into<Color>) -> Self {
        Self {
            fill: color.into(),
            ..Self::stroke(Color::None, 0.)
        }
    }
    pub fn edge(mut self, color: impl Into<Color>, width: f64) -> Self {
        self.stroke = color.into();
        self.width = width;
        self
    }
    pub fn opacity(mut self, alpha: f64) -> Self {
        self.opacity = alpha;
        self
    }
    pub fn dash(mut self, dash: Dash) -> Self {
        self.dash = dash;
        self
    }
    pub fn validate(self) -> Result<()> {
        if self.stroke == Color::Invalid || self.fill == Color::Invalid {
            return Err(Error::InvalidColor("unknown".into()));
        }
        if !(0.0..=1.0).contains(&self.opacity) || self.width < 0. || !self.width.is_finite() {
            return Err(Error::invalid(
                "opacity must be in [0,1] and stroke width nonnegative",
            ));
        }
        if let Dash::Custom(a, b) = self.dash
            && (!a.is_finite() || !b.is_finite() || a <= 0. || b <= 0.)
        {
            return Err(Error::invalid("dash lengths must be finite and positive"));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Anchor {
    #[default]
    Start,
    Middle,
    End,
}

#[derive(Clone, Debug)]
pub struct Text {
    pub point: Point,
    pub value: String,
    pub color: Color,
    pub size: f64,
    pub anchor: Anchor,
    pub rotation: f64,
    pub bold: bool,
    pub italic: bool,
    pub math: bool,
}
impl Text {
    pub fn new(point: Point, value: impl Into<String>, color: impl Into<Color>, size: f64) -> Self {
        Self {
            point,
            value: value.into(),
            color: color.into(),
            size,
            anchor: Anchor::Start,
            rotation: 0.,
            bold: false,
            italic: false,
            math: false,
        }
    }
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }
    pub fn rotate(mut self, degrees: f64) -> Self {
        self.rotation = degrees;
        self
    }
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    /// Mark this text as LaTeX math. The native renderer requires the math feature.
    pub fn math(mut self, enabled: bool) -> Self {
        self.math = enabled;
        self
    }
    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }
}

/// Filled subpaths are closed separately. No sentinel coordinates are required for gaps.
#[derive(Clone, Debug)]
pub enum Geometry {
    Path {
        parts: Vec<Vec<Point>>,
        closed: bool,
    },
    Rect(Rect, f64),
    Symbol {
        at: Point,
        marker: Marker,
        radius: f64,
        rotation: f64,
    },
}

#[derive(Clone, Debug)]
pub enum Group {
    Panel,
    Font(String),
    Clip(Rect),
    /// The order of the bounds is left, right, bottom, top in data space.
    Viewport {
        rect: Rect,
        bounds: [f64; 4],
        x: Scale,
        y: Scale,
        right: Option<(Scale, f64, f64)>,
        shared_x: bool,
        utc: bool,
    },
    Series(usize),
    Legend(usize),
}
#[derive(Clone, Debug)]
pub enum Node {
    Image {
        rect: Rect,
        image: Raster,
        smooth: bool,
    },
    Shape {
        geometry: Geometry,
        paint: Paint,
        tooltip: Option<String>,
    },
    Text(Text),
    Group(Group, Canvas),
}

/// Backend-independent drawing operations. Coordinates are in logical pixels.
#[derive(Clone, Debug, Default)]
pub struct Canvas(pub Vec<Node>);
impl Canvas {
    pub fn group(&mut self, group: Group, f: impl FnOnce(&mut Canvas) -> Result<()>) -> Result<()> {
        let mut inner = Self::default();
        f(&mut inner)?;
        self.0.push(Node::Group(group, inner));
        Ok(())
    }
    pub fn image(&mut self, rect: Rect, image: Raster, smooth: bool) {
        self.0.push(Node::Image {
            rect,
            image,
            smooth,
        });
    }
    pub fn shape(&mut self, geometry: Geometry, paint: Paint) {
        self.0.push(Node::Shape {
            geometry,
            paint,
            tooltip: None,
        });
    }
    pub fn tooltip(&mut self, label: impl Into<String>) {
        if let Some(Node::Shape { tooltip, .. }) = self.0.last_mut() {
            *tooltip = Some(label.into());
        }
    }
    pub fn text(&mut self, t: Text) {
        self.0.push(Node::Text(t));
    }
    pub fn label(
        &mut self,
        p: Point,
        label: impl Into<String>,
        anchor: Anchor,
        color: Color,
        size: f64,
    ) {
        self.text(Text::new(p, label, color, size).anchor(anchor));
    }
    pub fn line(&mut self, a: Point, b: Point, paint: Paint) {
        self.polyline(vec![a, b], paint);
    }
    pub fn polyline(&mut self, points: Vec<Point>, paint: Paint) {
        self.path(vec![points], false, paint)
    }
    pub fn polygon(&mut self, points: Vec<Point>, paint: Paint) {
        self.path(vec![points], true, paint)
    }
    pub fn path(&mut self, parts: Vec<Vec<Point>>, closed: bool, paint: Paint) {
        self.shape(Geometry::Path { parts, closed }, paint);
    }
    pub fn rect(&mut self, rect: Rect, paint: Paint) {
        self.rounded_rect(rect, 0., paint);
    }
    pub fn rounded_rect(&mut self, rect: Rect, radius: f64, paint: Paint) {
        self.shape(Geometry::Rect(rect, radius), paint);
    }
    pub fn symbol(&mut self, at: Point, marker: Marker, radius: f64, paint: Paint) {
        self.rotated_symbol(at, marker, radius, 0., paint);
    }
    pub fn rotated_symbol(
        &mut self,
        at: Point,
        marker: Marker,
        radius: f64,
        rotation: f64,
        paint: Paint,
    ) {
        if marker != Marker::None {
            self.shape(
                Geometry::Symbol {
                    at,
                    marker,
                    radius,
                    rotation,
                },
                paint,
            );
        }
    }
    pub fn circle(&mut self, at: Point, radius: f64, paint: Paint) {
        self.symbol(at, Marker::Circle, radius, paint);
    }
    pub fn arrow(&mut self, from: Point, to: Point, paint: Paint, head: f64) {
        self.line(from, to, paint);
        let dx = to.0 - from.0;
        let dy = to.1 - from.1;
        if dx == 0. && dy == 0. {
            return;
        }
        let angle = dy.atan2(dx);
        let head = head.min(dx.hypot(dy) / 2.);
        let at = (to.0 - head * angle.cos(), to.1 - head * angle.sin());
        self.rotated_symbol(
            at,
            Marker::Triangle,
            head,
            angle.to_degrees() + 90.,
            Paint::fill(paint.stroke).opacity(paint.opacity),
        );
    }

    pub fn validate(&self) -> Result<()> {
        let finite = |(x, y): Point| x.is_finite() && y.is_finite();
        for node in &self.0 {
            let valid = match node {
                Node::Image { rect, .. } => rect.valid() && rect.w > 0. && rect.h > 0.,
                Node::Text(t) => {
                    finite(t.point)
                        && t.color != Color::Invalid
                        && t.size > 0.
                        && t.size.is_finite()
                        && t.rotation.is_finite()
                }
                Node::Shape {
                    geometry, paint, ..
                } => {
                    paint.validate()?;
                    match geometry {
                        Geometry::Path { parts, .. } => parts.iter().flatten().copied().all(finite),
                        Geometry::Rect(r, rad) => r.valid() && rad.is_finite() && *rad >= 0.,
                        Geometry::Symbol {
                            at,
                            radius,
                            rotation,
                            ..
                        } => {
                            finite(*at)
                                && radius.is_finite()
                                && *radius >= 0.
                                && rotation.is_finite()
                        }
                    }
                }
                Node::Group(group, children) => {
                    children.validate()?;
                    match group {
                        Group::Clip(rect) => rect.valid(),
                        Group::Viewport { rect, bounds, .. } => {
                            rect.valid() && bounds.iter().all(|v| v.is_finite())
                        }
                        _ => true,
                    }
                }
            };
            if !valid {
                return Err(Error::invalid("invalid drawing coordinate or style"));
            }
        }
        Ok(())
    }
}

/// A complete immutable snapshot can be passed to any backend.
#[derive(Clone, Debug)]
pub struct Scene {
    pub width: u32,
    pub height: u32,
    pub title: String,
    pub description: String,
    pub canvas: Canvas,
}

impl Scene {
    pub fn validate(&self) -> Result<()> {
        if self.width == 0 || self.height == 0 {
            return Err(Error::TooSmall);
        }
        self.canvas.validate()
    }
}

pub trait Backend {
    type Output;
    fn render(&self, scene: &Scene) -> Result<Self::Output>;
}

/// Measured bounds for shared axes. Renderers without numeric axes need no overrides.
#[derive(Clone, Copy, Default, Debug)]
pub struct Shared {
    pub x: Option<(f64, f64)>,
    pub y: Option<(f64, f64)>,
    pub left: Option<f64>,
    pub right: Option<f64>,
    pub top: Option<f64>,
    pub bottom: Option<f64>,
}

/// Implement to define a new chart type, embeddable in any panel layout.
pub trait Draw: Send + Sync {
    fn draw(&self, canvas: &mut Canvas, rect: Rect, theme: &Theme, shared: Shared) -> Result<()>;
    fn measure(&self, _rect: Rect, _theme: &Theme, shared: Shared) -> Result<Shared> {
        Ok(shared)
    }
    fn bounds(&self) -> Result<Shared> {
        Ok(Shared::default())
    }
}

/// Approximate label width for layout. Renderers still shape the actual Unicode text.
pub fn text_width(text: &str, size: f64) -> f64 {
    text.chars()
        .map(|c| match c {
            ' ' | '.' | ',' | ':' | 'i' | 'j' | 'l' | '!' | '|' => 0.33,
            'm' | 'M' | 'w' | 'W' | 'Ж' | 'Ш' | 'Щ' | 'Ю' | 'Ы' => 0.96,
            '\u{300}'..='\u{36f}' => 0.,
            '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{1f000}'..='\u{1faff}' => 1.,
            _ => 0.65,
        })
        .sum::<f64>()
        * size
}

/// A packed RGBA8 image with straight alpha, row-major from the top left.
#[derive(Clone, Debug)]
pub struct Raster {
    width: u32,
    height: u32,
    rgba: std::sync::Arc<[u8]>,
}
impl Raster {
    pub fn new(width: u32, height: u32, rgba: impl Into<std::sync::Arc<[u8]>>) -> Result<Self> {
        let rgba = rgba.into();
        let size = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4));
        if size != Some(rgba.len()) || rgba.is_empty() {
            return Err(Error::invalid(
                "RGBA byte count does not match image dimensions",
            ));
        }
        Ok(Self {
            width,
            height,
            rgba,
        })
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}
