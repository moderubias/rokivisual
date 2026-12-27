use crate::{Error, Result};
use std::fmt;

/// An sRGB color, independent of the output renderer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Color {
    Rgb(u8, u8, u8),
    None,
    /// Invalid style literals are reported when the chart is rendered.
    Invalid,
}

impl Color {
    pub const BLACK: Self = Self::Rgb(0, 0, 0);
    pub const WHITE: Self = Self::Rgb(255, 255, 255);
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::Rgb(r, g, b)
    }

    pub fn parse(raw: &str) -> Result<Self> {
        let color = Self::from(raw);
        if color == Self::Invalid {
            Err(Error::InvalidColor(raw.into()))
        } else {
            Ok(color)
        }
    }

    pub fn mix(self, other: Self, t: f64) -> Self {
        if let (Self::Rgb(r, g, b), Self::Rgb(x, y, z)) = (self, other) {
            let channel =
                |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t.clamp(0., 1.)).round() as u8;
            Self::Rgb(channel(r, x), channel(g, y), channel(b, z))
        } else if t < 0.5 {
            self
        } else {
            other
        }
    }

    /// Choose a contrasting foreground for an opaque fill.
    pub fn contrast(self) -> Self {
        let Self::Rgb(r, g, b) = self else {
            return Self::BLACK;
        };
        let linear = |c: u8| {
            let x = c as f64 / 255.;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        if 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b) > 0.179 {
            Self::BLACK
        } else {
            Self::WHITE
        }
    }
}

impl From<&str> for Color {
    fn from(raw: &str) -> Self {
        if let Some(hex) = raw.strip_prefix('#') {
            if !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Self::Invalid;
            }
            return match (hex.len(), u32::from_str_radix(hex, 16)) {
                (6, Ok(n)) => Self::Rgb((n >> 16) as u8, (n >> 8) as u8, n as u8),
                (3, Ok(n)) => Self::Rgb(
                    (n >> 8) as u8 * 17,
                    ((n >> 4) & 15) as u8 * 17,
                    (n & 15) as u8 * 17,
                ),
                _ => Self::Invalid,
            };
        }
        match raw.to_ascii_lowercase().as_str() {
            "none" | "transparent" => Self::None,
            "white" => Self::WHITE,
            "black" => Self::BLACK,
            "red" => Self::Rgb(255, 0, 0),
            "green" => Self::Rgb(0, 128, 0),
            "blue" => Self::Rgb(0, 0, 255),
            "orange" => Self::Rgb(255, 165, 0),
            "purple" => Self::Rgb(128, 0, 128),
            "yellow" => Self::Rgb(255, 255, 0),
            "cyan" => Self::Rgb(0, 255, 255),
            "magenta" => Self::Rgb(255, 0, 255),
            "gray" | "grey" => Self::Rgb(128, 128, 128),
            "navy" => Self::Rgb(0, 0, 128),
            "teal" => Self::Rgb(0, 128, 128),
            "pink" => Self::Rgb(255, 192, 203),
            _ => Self::Invalid,
        }
    }
}

impl From<(u8, u8, u8)> for Color {
    fn from(c: (u8, u8, u8)) -> Self {
        Self::Rgb(c.0, c.1, c.2)
    }
}
impl From<String> for Color {
    fn from(c: String) -> Self {
        Self::from(c.as_str())
    }
}
impl From<&String> for Color {
    fn from(c: &String) -> Self {
        Self::from(c.as_str())
    }
}
impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rgb(r, g, b) => write!(f, "#{r:02x}{g:02x}{b:02x}"),
            Self::None => write!(f, "none"),
            Self::Invalid => write!(f, "invalid"),
        }
    }
}

/// A reusable discrete palette or interpolated colormap.
#[derive(Clone, Debug)]
pub struct Palette(pub Vec<Color>);

impl Palette {
    pub fn new(colors: impl IntoIterator<Item = impl Into<Color>>) -> Self {
        Self(colors.into_iter().map(Into::into).collect())
    }

    pub fn validate(&self) -> Result<()> {
        if self.0.is_empty() || self.0.contains(&Color::Invalid) {
            return Err(Error::invalid("a palette needs at least one valid color"));
        }
        Ok(())
    }

    /// Wrap around for categorical series.
    pub fn at(&self, index: usize) -> Color {
        if self.0.is_empty() {
            Color::Invalid
        } else {
            self.0[index % self.0.len()]
        }
    }

    /// Interpolate between equally spaced stops and clamp outside 0..=1.
    pub fn sample(&self, t: f64) -> Color {
        if self.0.len() < 2 {
            return self.at(0);
        }
        let u = t.clamp(0., 1.) * (self.0.len() - 1) as f64;
        let i = (u as usize).min(self.0.len() - 2);
        self.0[i].mix(self.0[i + 1], u - i as f64)
    }
    pub fn reversed(mut self) -> Self {
        self.0.reverse();
        self
    }
    pub fn vivid() -> Self {
        Self::new([
            "#1561c1", "#d45228", "#078077", "#7b47bd", "#b02f6b", "#8a6700", "#326479", "#547421",
        ])
    }
    pub fn colorblind() -> Self {
        Self::new([
            "#0072b2", "#d55e00", "#009e73", "#cc79a7", "#56b4e9", "#e69f00", "#000000", "#f0e442",
        ])
    }
    pub fn viridis() -> Self {
        Self::new([
            "#440154", "#482878", "#3e4989", "#31688e", "#26828e", "#1f9e89", "#35b779", "#6ece58",
            "#b5de2b", "#fde725",
        ])
    }
    pub fn magma() -> Self {
        Self::new([
            "#000004", "#231151", "#5f187f", "#982d80", "#d3436e", "#f8765c", "#febb81", "#fcfdbf",
        ])
    }
    pub fn diverging() -> Self {
        Self::new([
            "#2b54a3", "#6ea4d4", "#d3ebf5", "#f8f7f4", "#fbd9bc", "#e57852", "#ac2740",
        ])
    }
    pub fn ocean() -> Self {
        Self::new(["#202251", "#1d6196", "#0e9794", "#68c98f", "#f7e76f"])
    }
    pub fn gray() -> Self {
        Self::new(["#101419", "#ffffff"])
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
    DashDot,
    Custom(f64, f64),
}
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Marker {
    #[default]
    Circle,
    Square,
    Triangle,
    Diamond,
    Plus,
    Cross,
    Star,
    None,
}
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum GridLines {
    None,
    X,
    #[default]
    Y,
    Both,
}
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Legend {
    #[default]
    Top,
    Right,
    Bottom,
    Hidden,
    Inside,
}

/// All sizes are in logical pixels, before output scaling.
#[derive(Clone, Debug)]
pub struct Theme {
    pub background: Color,
    pub panel: Color,
    pub ink: Color,
    pub muted: Color,
    pub grid: Color,
    pub axis: Color,
    pub positive: Color,
    pub negative: Color,
    pub missing: Color,
    pub palette: Palette,
    pub colormap: Palette,
    pub font: String,
    pub font_size: f64,
    pub title_size: f64,
    pub line_width: f64,
    pub marker_size: f64,
    pub grid_lines: GridLines,
    pub frame: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}
impl Theme {
    pub fn light() -> Self {
        Self {
            background: Color::WHITE,
            panel: Color::WHITE,
            ink: "#15283d".into(),
            muted: "#50657b".into(),
            grid: "#e0e7f0".into(),
            axis: "#a7b9cd".into(),
            positive: "#06826a".into(),
            negative: "#c84646".into(),
            missing: "#e4e9ef".into(),
            palette: Palette::vivid(),
            colormap: Palette::ocean(),
            font: "DejaVu Sans, sans-serif".into(),
            font_size: 12.,
            title_size: 20.,
            line_width: 2.4,
            marker_size: 4.2,
            grid_lines: GridLines::Y,
            frame: false,
        }
    }
    pub fn dark() -> Self {
        Self {
            background: "#101a29".into(),
            panel: "#101a29".into(),
            ink: "#f2f6ff".into(),
            muted: "#b7c8dd".into(),
            grid: "#2a394e".into(),
            axis: "#4a5f78".into(),
            positive: "#39d3af".into(),
            negative: "#ff7c77".into(),
            missing: "#3a4655".into(),
            palette: Palette::new([
                "#6ab4ff", "#ffb061", "#35d2be", "#ba9efa", "#ff82ac", "#fcdf6c",
            ]),
            ..Self::light()
        }
    }
    pub fn paper() -> Self {
        Self {
            font: "DejaVu Serif, serif".into(),
            ink: Color::BLACK,
            muted: "#252525".into(),
            axis: "#323232".into(),
            palette: Palette::colorblind(),
            colormap: Palette::viridis(),
            font_size: 12.,
            title_size: 17.,
            line_width: 1.75,
            marker_size: 3.5,
            grid_lines: GridLines::None,
            frame: true,
            ..Self::light()
        }
    }
    pub fn minimal() -> Self {
        Self {
            grid_lines: GridLines::None,
            ..Self::light()
        }
    }
    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = palette;
        self
    }
    pub fn font(mut self, font: impl Into<String>) -> Self {
        self.font = font.into();
        self
    }
    pub fn font_size(mut self, size: f64) -> Self {
        self.font_size = size;
        self
    }
    pub fn background(mut self, color: impl Into<Color>) -> Self {
        self.background = color.into();
        self.panel = self.background;
        self
    }
    pub fn validate(&self) -> Result<()> {
        self.palette.validate()?;
        self.colormap.validate()?;
        if [
            self.background,
            self.panel,
            self.ink,
            self.muted,
            self.grid,
            self.axis,
            self.positive,
            self.negative,
            self.missing,
        ]
        .contains(&Color::Invalid)
        {
            return Err(Error::invalid("invalid theme color"));
        }
        if [
            self.font_size,
            self.title_size,
            self.line_width,
            self.marker_size,
        ]
        .iter()
        .any(|&v| !v.is_finite() || v <= 0.)
        {
            return Err(Error::invalid("theme sizes must be positive and finite"));
        }
        Ok(())
    }
}
