use rokivisual_core::*;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub x: Domain,
    pub y: Domain,
}
impl Default for Bounds {
    fn default() -> Self {
        Self::empty()
    }
}
impl Bounds {
    pub fn empty() -> Self {
        Self {
            x: Domain::empty(),
            y: Domain::empty(),
        }
    }
    pub fn new(x: impl Into<Domain>, y: impl Into<Domain>) -> Self {
        Self {
            x: x.into(),
            y: y.into(),
        }
    }
    pub fn include(&mut self, (x, y): Point) {
        if x.is_finite() && y.is_finite() {
            self.x.include(x);
            self.y.include(y);
        }
    }
    pub fn points(points: &[Point]) -> Result<Self> {
        let mut b = Self::empty();
        for &p in points {
            b.include(p);
        }
        if b.x.is_empty() {
            Err(Error::Empty)
        } else {
            Ok(b)
        }
    }
}

/// Which symbol to show next to a label in the legend.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Key {
    #[default]
    Line,
    Dot,
    Patch,
}

/// Optional fields inherit from the figure's theme on each render.
#[derive(Clone, Default, Debug)]
pub struct Style {
    pub palette_index: Option<usize>,
    pub link_previous: bool,
    pub label: String,
    pub color: Option<Color>,
    pub fill: Option<Color>,
    pub width: Option<f64>,
    pub opacity: Option<f64>,
    pub marker: Option<Marker>,
    pub marker_size: Option<f64>,
    pub marker_edge: Option<(Color, f64)>,
    pub dash: Dash,
    pub z: i32,
    pub secondary: bool,
    pub value_labels: bool,
    pub max_points: Option<usize>,
    pub tolerance: Option<f64>,
}
impl Style {
    pub fn resolve(&self, theme: &Theme, index: usize) -> Result<Resolved> {
        let color = self
            .color
            .unwrap_or_else(|| theme.palette.at(self.palette_index.unwrap_or(index)));
        let style = Resolved {
            color,
            fill: self.fill.unwrap_or(color),
            width: self.width.unwrap_or(theme.line_width),
            opacity: self.opacity.unwrap_or(1.),
            marker: self.marker,
            marker_edge: self.marker_edge,
            marker_size: self.marker_size.unwrap_or(theme.marker_size),
            dash: self.dash,
            value_labels: self.value_labels,
            max_points: self.max_points,
            tolerance: self.tolerance,
        };
        style.stroke().validate()?;
        style.patch().validate()?;
        if let Some((c, w)) = self.marker_edge {
            Paint::stroke(c, w).validate()?;
        }
        if !style.marker_size.is_finite() || style.marker_size <= 0. {
            return Err(Error::invalid("marker size must be positive"));
        }
        if self.tolerance.is_some_and(|t| t < 0. || !t.is_finite()) {
            return Err(Error::invalid(
                "line tolerance must be finite and nonnegative",
            ));
        }
        if self.max_points.is_some_and(|n| n < 3) {
            return Err(Error::invalid("downsampling needs at least 3 points"));
        }
        Ok(style)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Resolved {
    pub color: Color,
    pub fill: Color,
    pub width: f64,
    pub opacity: f64,
    pub marker: Option<Marker>,
    pub marker_size: f64,
    pub marker_edge: Option<(Color, f64)>,
    pub dash: Dash,
    pub value_labels: bool,
    pub max_points: Option<usize>,
    pub tolerance: Option<f64>,
}
impl Resolved {
    pub fn stroke(self) -> Paint {
        Paint::stroke(self.color, self.width)
            .dash(self.dash)
            .opacity(self.opacity)
    }
    pub fn patch(self) -> Paint {
        Paint::fill(self.fill).opacity(self.opacity)
    }
}

/// Render context for an overlay. Input points are in data coordinates.
/// Use `area.canvas` directly for primitives in pixel coordinates.
pub struct PlotArea<'a> {
    pub canvas: &'a mut Canvas,
    pub rect: Rect,
    pub theme: &'a Theme,
    pub style: Resolved,
    pub x: Mapping,
    pub y: Mapping,
}
impl PlotArea<'_> {
    pub fn px(&self, v: f64) -> f64 {
        self.rect.x + self.rect.w * self.x.fraction(v)
    }
    pub fn py(&self, v: f64) -> f64 {
        self.rect.bottom() - self.rect.h * self.y.fraction(v)
    }
    pub fn project(&self, (x, y): Point) -> Point {
        (self.px(x), self.py(y))
    }
    pub fn unproject(&self, (x, y): Point) -> Point {
        (
            self.x.value((x - self.rect.x) / self.rect.w),
            self.y.value((self.rect.bottom() - y) / self.rect.h),
        )
    }
    pub fn line(&mut self, from: Point, to: Point, paint: Paint) {
        self.canvas
            .line(self.project(from), self.project(to), paint);
    }
    pub fn polyline(&mut self, points: impl IntoIterator<Item = Point>, paint: Paint) {
        let ps = points.into_iter().map(|p| self.project(p)).collect();
        self.canvas.polyline(ps, paint);
    }
    pub fn polygon(&mut self, points: impl IntoIterator<Item = Point>, paint: Paint) {
        let ps = points.into_iter().map(|p| self.project(p)).collect();
        self.canvas.polygon(ps, paint);
    }
    pub fn rect(&mut self, a: Point, b: Point, paint: Paint) {
        self.canvas
            .rect(Rect::between(self.project(a), self.project(b)), paint);
    }
    pub fn circle(&mut self, point: Point, radius: f64, paint: Paint) {
        self.canvas.circle(self.project(point), radius, paint);
    }
    pub fn text(&mut self, point: Point, label: impl Into<String>) {
        self.canvas.label(
            self.project(point),
            label,
            Anchor::Middle,
            self.style.color,
            self.theme.font_size,
        );
    }
}

type Painter = dyn Fn(&mut PlotArea<'_>) -> Result<()> + Send + Sync;

/// A composable data-space artist. It contributes its own bounds and paints
/// inside the final, clipped coordinate system after every axis is resolved.
#[derive(Clone)]
pub struct Layer {
    pub bounds: Bounds,
    pub style: Style,
    pub key: Key,
    paint: Arc<Painter>,
}
impl Layer {
    pub fn new(
        bounds: Bounds,
        paint: impl Fn(&mut PlotArea<'_>) -> Result<()> + Send + Sync + 'static,
    ) -> Self {
        Self {
            bounds,
            paint: Arc::new(paint),
            style: Style::default(),
            key: Key::Line,
        }
    }
    pub fn draw(&self, area: &mut PlotArea<'_>) -> Result<()> {
        (self.paint)(area)
    }
    pub fn key(mut self, key: Key) -> Self {
        self.key = key;
        self
    }
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.style.label = text.into();
        self
    }
    pub fn color(mut self, c: impl Into<Color>) -> Self {
        self.style.color = Some(c.into());
        self
    }
    pub fn opacity(mut self, a: f64) -> Self {
        self.style.opacity = Some(a);
        self
    }
    pub fn z_index(mut self, z: i32) -> Self {
        self.style.z = z;
        self
    }
    pub fn secondary_y(mut self) -> Self {
        self.style.secondary = true;
        self
    }
}
