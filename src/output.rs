use rokivisual_core::*;
use rokivisual_plot::Cartesian;
use rokivisual_render::{Html, Svg};
use std::path::Path;
use std::sync::Arc;
use std::{fs, process::Command};

#[derive(Clone, Default)]
struct Overrides {
    background: Option<Color>,
    palette: Option<Palette>,
    font: Option<String>,
    size: Option<f64>,
}

/// An owned chart. Output methods borrow it. Cloned layers share their data.
#[derive(Clone)]
#[must_use = "use .svg(), .save(path) or .show() to render the chart"]
pub struct Chart<T = Cartesian> {
    pub(crate) body: T,
    title: String,
    subtitle: String,
    caption: String,
    description: String,
    align: Anchor,
    size: (u32, u32),
    #[cfg(feature = "png")]
    dpi: f64,
    theme: Option<Theme>,
    overrides: Overrides,
    insets: Vec<(Rect, Arc<dyn Draw>)>,
}
impl<T: Draw> Chart<T> {
    /// Wrap a built-in or custom drawing in a figure.
    pub fn new(body: T) -> Self {
        Self {
            body,
            title: String::new(),
            subtitle: String::new(),
            caption: String::new(),
            description: String::new(),
            size: (800, 480),
            #[cfg(feature = "png")]
            dpi: 96.,
            align: Anchor::Start,
            theme: None,
            overrides: Overrides::default(),
            insets: Vec::new(),
        }
    }
    /// Inspect the underlying panel, including layers and axis metadata.
    pub fn body(&self) -> &T {
        &self.body
    }
    /// Borrow the panel for in-place edits, e.g. before rendering another frame.
    pub fn body_mut(&mut self) -> &mut T {
        &mut self.body
    }
    /// Extract the panel without its figure-level title, theme and dimensions.
    pub fn into_body(self) -> T {
        self.body
    }
    /// Set the heading above the panel.
    pub fn title(mut self, text: impl Into<String>) -> Self {
        self.title = text.into();
        self
    }
    /// Set a second line of explanatory text below the heading.
    pub fn subtitle(mut self, text: impl Into<String>) -> Self {
        self.subtitle = text.into();
        self
    }
    /// Align the heading and subtitle to the left, center or right.
    pub fn title_align(mut self, anchor: Anchor) -> Self {
        self.align = anchor;
        self
    }
    /// Set the footer, e.g. data source and sample size.
    pub fn caption(mut self, text: impl Into<String>) -> Self {
        self.caption = text.into();
        self
    }
    /// Supply an accessible text description for the root of the figure.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = text.into();
        self
    }
    /// Set the logical pixel dimensions of a standalone figure.
    pub fn size(mut self, w: u32, h: u32) -> Self {
        self.size = (w, h);
        self
    }
    /// Physical figure size rounded to the nearest 1/96 inch.
    pub fn inches(self, width: f64, height: f64) -> Self {
        let px = |inches: f64| {
            if inches.is_finite() && inches * 96. <= u32::MAX as f64 {
                (inches * 96.).round() as u32
            } else {
                0
            }
        };
        self.size(px(width), px(height))
    }
    /// PNG dots per inch for this canvas, without changing text or layout.
    #[cfg(feature = "png")]
    pub fn dpi(mut self, dpi: f64) -> Self {
        self.dpi = dpi;
        self
    }
    /// A grid's theme is inherited by every panel without its own theme.
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = Some(theme);
        self
    }
    /// Override categorical series colors while inheriting other theme settings.
    pub fn palette(mut self, palette: Palette) -> Self {
        self.overrides.palette = Some(palette);
        self
    }
    /// Set canvas and panel backgrounds. Use `Color::None` for transparency.
    pub fn background(mut self, c: impl Into<Color>) -> Self {
        self.overrides.background = Some(c.into());
        self
    }
    /// Set the text face or a comma-separated fallback list.
    pub fn font(mut self, font: impl Into<String>) -> Self {
        self.overrides.font = Some(font.into());
        self
    }
    /// Set the base text size in logical pixels.
    pub fn font_size(mut self, px: f64) -> Self {
        self.overrides.size = Some(px);
        self
    }

    /// Overlay a panel, using fractions of the outer figure from the top left.
    pub fn inset<U: Draw + 'static>(mut self, bounds: Rect, chart: Chart<U>) -> Self {
        self.insets.push((bounds, Arc::new(chart)));
        self
    }

    /// Build the same typed scene used by all built-in backends.
    pub fn scene(&self) -> Result<Scene> {
        let (width, height) = self.size;
        let mut canvas = Canvas::default();
        self.draw(
            &mut canvas,
            Rect::new(0., 0., width.into(), height.into()),
            &Theme::default(),
            Shared::default(),
        )?;
        let scene = Scene {
            width,
            height,
            title: self.title.clone(),
            description: self.description.clone(),
            canvas,
        };
        scene.validate()?;
        Ok(scene)
    }
    /// Pass the complete validated scene to a custom or built-in output backend.
    pub fn render<B: Backend>(&self, backend: B) -> Result<B::Output> {
        backend.render(&self.scene()?)
    }
    /// Return a self-contained SVG string without file or display access.
    pub fn svg(&self) -> Result<String> {
        self.render(Svg)
    }
    /// An offline interactive document, including the complete SVG fallback.
    pub fn html(&self) -> Result<String> {
        self.render(Html)
    }
    /// Render PNG bytes with the configured pixel density, default 96 dpi.
    #[cfg(feature = "png")]
    pub fn png(&self) -> Result<Vec<u8>> {
        self.png_at(self.dpi / 96.)
    }
    /// Raster scale relative to logical pixels, e.g. 2.0 for a high DPI display.
    #[cfg(feature = "png")]
    pub fn png_at(&self, scale: f64) -> Result<Vec<u8>> {
        self.render(rokivisual_render::Png { scale })
    }
    /// Return a single-page vector PDF. Embedded raster images stay rasterized.
    #[cfg(feature = "pdf")]
    pub fn pdf(&self) -> Result<Vec<u8>> {
        self.render(rokivisual_render::Pdf::default())
    }

    /// Encode a non-PNG bitmap using the same logical canvas and pixel density.
    #[cfg(feature = "raster")]
    pub fn bitmap(&self, format: rokivisual_render::BitmapFormat) -> Result<Vec<u8>> {
        self.render(rokivisual_render::Bitmap {
            format,
            scale: self.dpi / 96.,
        })
    }

    /// The extension selects the backend. Finish rendering before opening the file.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let bytes = match ext.as_str() {
            "svg" => self.svg()?.into_bytes(),
            "html" | "htm" => self.html()?.into_bytes(),
            #[cfg(feature = "png")]
            "png" => self.png()?,
            #[cfg(feature = "pdf")]
            "pdf" => self.pdf()?,
            #[cfg(feature = "postscript")]
            "ps" | "eps" => self.render(rokivisual_render::PostScript {
                encapsulated: ext == "eps",
            })?,
            #[cfg(feature = "raster")]
            "jpg" | "jpeg" => self.bitmap(rokivisual_render::BitmapFormat::Jpeg(92))?,
            #[cfg(feature = "raster")]
            "bmp" => self.bitmap(rokivisual_render::BitmapFormat::Bmp)?,
            #[cfg(feature = "raster")]
            "webp" => self.bitmap(rokivisual_render::BitmapFormat::WebP)?,
            #[cfg(feature = "raster")]
            "tif" | "tiff" => self.bitmap(rokivisual_render::BitmapFormat::Tiff)?,
            _ => return Err(Error::UnsupportedFormat),
        };
        fs::write(path, bytes)?;
        Ok(())
    }

    /// Leave an SVG in the temporary directory and launch the system viewer.
    pub fn show(&self) -> Result<()> {
        open_viewer(&self.svg()?, "svg")
    }
    /// Open an interactive HTML document in the system browser.
    pub fn explore(&self) -> Result<()> {
        open_viewer(&self.html()?, "html")
    }

    fn resolve_theme(&self, parent: &Theme) -> Theme {
        let mut t = self.theme.as_ref().unwrap_or(parent).clone();
        if let Some(bg) = self.overrides.background {
            t.background = bg;
            t.panel = bg;
        }
        if let Some(palette) = &self.overrides.palette {
            t.palette.clone_from(palette);
        }
        if let Some(font) = &self.overrides.font {
            t.font.clone_from(font);
        }
        if let Some(size) = self.overrides.size {
            t.font_size = size;
        }
        t
    }
    fn content(&self, r: Rect, t: &Theme) -> Rect {
        let mut top = 0.;
        if !self.title.is_empty() {
            top += t.title_size * 1.65;
        }
        if !self.subtitle.is_empty() {
            top += t.font_size * 1.8;
        }
        if top > 0. {
            top += t.font_size * 0.4;
        }
        let bottom = if self.caption.is_empty() {
            0.
        } else {
            t.font_size * 2.15
        };
        Rect::new(r.x, r.y + top, r.w, r.h - top - bottom)
    }

    fn header(&self, c: &mut Canvas, r: Rect, t: &Theme) {
        let pad = t.font_size * 1.65;
        let x = match self.align {
            Anchor::Start => r.x + pad,
            Anchor::Middle => r.center().0,
            Anchor::End => r.right() - pad,
        };
        let fit = |text: &str, fs: f64| fs.min((r.w - 2. * pad) / text_width(text, 1.).max(1.));
        let mut y = r.y + t.font_size * 0.5;
        if !self.title.is_empty() {
            y += t.title_size * 1.25;
            c.text(
                Text::new((x, y), &self.title, t.ink, fit(&self.title, t.title_size))
                    .anchor(self.align)
                    .bold(),
            );
        }
        if !self.subtitle.is_empty() {
            y += t.font_size * 1.7;
            c.label(
                (x, y),
                &self.subtitle,
                self.align,
                t.muted,
                fit(&self.subtitle, t.font_size * 1.08),
            );
        }
        if !self.caption.is_empty() {
            c.label(
                (r.x + pad, r.bottom() - t.font_size),
                &self.caption,
                Anchor::Start,
                t.muted,
                fit(&self.caption, t.font_size * 0.93),
            );
        }
    }
}

impl<T: Draw> Draw for Chart<T> {
    fn bounds(&self) -> Result<Shared> {
        self.body.bounds()
    }
    fn measure(&self, r: Rect, theme: &Theme, shared: Shared) -> Result<Shared> {
        let t = &self.resolve_theme(theme);
        t.validate()?;
        let body = self.content(r, t);
        let mut info = self.body.measure(body, t, shared)?;
        info.top = info.top.map(|v| v + body.y - r.y);
        info.bottom = info.bottom.map(|v| v + r.bottom() - body.bottom());
        Ok(info)
    }
    fn draw(&self, c: &mut Canvas, r: Rect, theme: &Theme, mut shared: Shared) -> Result<()> {
        let t = &self.resolve_theme(theme);
        t.validate()?;
        r.require(144., 105.)?;
        let body = self.content(r, t);
        body.require(80., 55.)?;
        shared.top = shared.top.map(|v| v - (body.y - r.y));
        shared.bottom = shared.bottom.map(|v| v - (r.bottom() - body.bottom()));
        c.group(Group::Panel, |c| {
            c.group(Group::Font(t.font.clone()), |c| {
                if t.background != Color::None {
                    c.rect(r, Paint::fill(t.background));
                }
                self.header(c, r, t);
                self.body.draw(c, body, t, shared)?;
                for (p, inset) in &self.insets {
                    if !p.valid() || p.x < 0. || p.y < 0. || p.right() > 1. || p.bottom() > 1. {
                        return Err(Error::invalid("inset must fit inside [0,1]²"));
                    }
                    let inner = Rect::new(r.x + p.x * r.w, r.y + p.y * r.h, p.w * r.w, p.h * r.h);
                    c.group(Group::Clip(inner), |c| {
                        inset.draw(c, inner, t, Shared::default())
                    })?;
                }
                Ok(())
            })
        })
    }
}

fn open_viewer(data: &str, extension: &str) -> Result<()> {
    use std::io::Write;
    let temp = std::env::temp_dir();
    let name = std::collections::hash_map::RandomState::new();
    use std::hash::BuildHasher;
    let path = temp.join(format!(
        "rokivisual-{:016x}.{extension}",
        name.hash_one(std::process::id())
    ));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(&path)?.write_all(data.as_bytes())?;
    let viewer = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    };
    let status = Command::new(viewer).arg(path).status()?;
    if !status.success() {
        return Err(std::io::Error::other(format!("{viewer} failed: {status}")).into());
    }
    Ok(())
}
