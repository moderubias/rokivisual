use crate::{Svg, svg::escape};
use rokivisual_core::{Backend, Error, Result, Scene};
use std::fmt::Write;
use std::path::Path;

/// Generate scenes on demand. Only one uncompressed frame is needed at a time.
pub struct Animation<F> {
    count: usize,
    pub(crate) fps: f64,
    repeat: bool,
    generate: F,
}
impl<F: Fn(usize) -> Result<Scene>> Animation<F> {
    pub fn new(count: usize, generate: F) -> Self {
        Self {
            count,
            fps: 24.,
            repeat: true,
            generate,
        }
    }
    pub fn fps(mut self, fps: f64) -> Self {
        self.fps = fps;
        self
    }
    pub fn repeat(mut self, on: bool) -> Self {
        self.repeat = on;
        self
    }
    pub fn frame(&self, i: usize) -> Result<Scene> {
        if i >= self.count {
            return Err(Error::invalid("frame index out of bounds"));
        }
        (self.generate)(i)
    }
    pub(crate) fn first(&self) -> Result<Scene> {
        if self.count == 0 {
            return Err(Error::Empty);
        }
        if !self.fps.is_finite() || !(0.1..=100.).contains(&self.fps) {
            return Err(Error::invalid("expected 0.1 to 100 frames per second"));
        }
        self.frame(0)
    }
    pub(crate) fn frames(
        &self,
        first: Scene,
        mut f: impl FnMut(usize, &Scene) -> Result<()>,
    ) -> Result<()> {
        let size = (first.width, first.height);
        f(0, &first)?;
        drop(first);
        for i in 1..self.count {
            let frame = self.frame(i)?;
            if (frame.width, frame.height) != size {
                return Err(Error::invalid(format!(
                    "canvas dimensions changed at frame {i}"
                )));
            }
            f(i, &frame)?;
        }
        Ok(())
    }
    /// Offline player, paused initially, with keyboard-accessible frame scrubbing.
    pub fn html(&self) -> Result<String> {
        let first = self.first()?;
        let mut html = format!(
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><link rel="icon" href="data:,">
<title>{}</title><style>{}section > svg {{max-width:100%;height:auto;display:block}} input {{flex:auto;min-width:100px}}</style></head>
<body><main data-fps="{}" data-repeat="{}"><nav><button>Play</button>
<input type="range" min="0" max="{}" value="0" aria-label="Frame"><output>1 / {}</output></nav>"#,
            escape(&first.title),
            include_str!("viewer.css"),
            self.fps,
            self.repeat,
            self.count - 1,
            self.count
        );
        self.frames(first, |i, frame| {
            let hidden = if i == 0 { "" } else { " hidden" };
            write!(html, "<section{hidden}>{}</section>", Svg.render(frame)?).unwrap();
            Ok(())
        })?;
        html.push_str("</main><script>");
        html.push_str(include_str!("animation.js"));
        html.push_str("</script></body></html>");
        Ok(html)
    }

    /// GIF delay is quantized to hundredths of a second using cumulative
    /// timestamps. Alpha is composited onto white.
    #[cfg(feature = "gif")]
    pub fn gif(&self) -> Result<Vec<u8>> {
        let first = self.first()?;
        let dim = |px| u16::try_from(px).map_err(|_| Error::invalid("GIF dimensions must fit u16"));
        let (w, h) = (dim(first.width)?, dim(first.height)?);
        if w == 0 || h == 0 {
            return Err(Error::TooSmall);
        }
        let err = |e: gif::EncodingError| Error::Backend(e.to_string());
        let mut encoder = gif::Encoder::new(Vec::new(), w, h, &[]).map_err(err)?;
        if self.repeat {
            encoder.set_repeat(gif::Repeat::Infinite).map_err(err)?;
        }
        self.frames(first, |i, scene| {
            let mut image = crate::export::on_white(crate::export::raster(scene, 1.)?);
            let mut frame = gif::Frame::from_rgba_speed(w, h, &mut image, 10);
            let time = |i: usize| (100. * i as f64 / self.fps).round();
            frame.delay = (time(i + 1) - time(i)).max(1.) as u16;
            encoder.write_frame(&frame).map_err(err)
        })?;
        encoder.into_inner().map_err(err)
    }
    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let data = match ext.as_str() {
            "html" | "htm" => self.html()?.into_bytes(),
            #[cfg(feature = "gif")]
            "gif" => self.gif()?,
            #[cfg(feature = "video")]
            "mp4" => self.video(crate::VideoFormat::Mp4)?,
            #[cfg(feature = "video")]
            "webm" => self.video(crate::VideoFormat::WebM)?,
            _ => return Err(Error::UnsupportedFormat),
        };
        std::fs::write(path, data)?;
        Ok(())
    }
}
