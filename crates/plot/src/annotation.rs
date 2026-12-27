use crate::{Bounds, Key, Layer};
use rokivisual_core::*;

pub fn guide(v: f64, vertical: bool) -> Result<Layer> {
    if !v.is_finite() {
        return Err(Error::InvalidRange);
    }
    let mut layer = Layer::new(Bounds::empty(), move |area| {
        let r = area.rect;
        let (a, b) = if vertical {
            let x = area.px(v);
            ((x, r.y), (x, r.bottom()))
        } else {
            let y = area.py(v);
            ((r.x, y), (r.right(), y))
        };
        area.canvas.line(a, b, area.style.stroke());
        Ok(())
    })
    .z_index(-2);
    layer.style.dash = Dash::Dashed;
    layer.style.width = Some(1.3);
    Ok(layer)
}

pub fn span(start: f64, end: f64, vertical: bool) -> Result<Layer> {
    if !start.is_finite() || !end.is_finite() || end <= start {
        return Err(Error::InvalidRange);
    }
    Ok(Layer::new(Bounds::empty(), move |area| {
        let r = area.rect;
        let rect = if vertical {
            Rect::between((area.px(start), r.y), (area.px(end), r.bottom()))
        } else {
            Rect::between((r.x, area.py(start)), (r.right(), area.py(end)))
        };
        area.canvas.rect(rect, area.style.patch());
        Ok(())
    })
    .opacity(0.13)
    .key(Key::Patch)
    .z_index(-10))
}

/// Label in data coordinates. Offsets and font size are in logical pixels.
#[derive(Clone, Debug)]
pub struct Annotation {
    pub text: String,
    pub at: Point,
    pub offset: Point,
    pub arrow: bool,
    pub math: bool,
    pub rotation: f64,
    pub size: Option<f64>,
    pub anchor: Anchor,
    pub background: Option<Color>,
}

impl Annotation {
    pub fn new(at: Point, text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            at,
            offset: (0., -10.),
            arrow: false,
            math: false,
            rotation: 0.,
            size: None,
            anchor: Anchor::Middle,
            background: None,
        }
    }
    pub fn offset(mut self, x: f64, y: f64) -> Self {
        self.offset = (x, y);
        self
    }
    pub fn math(mut self, on: bool) -> Self {
        self.math = on;
        self
    }
    pub fn arrow(mut self, on: bool) -> Self {
        self.arrow = on;
        self
    }
    pub fn rotate(mut self, degrees: f64) -> Self {
        self.rotation = degrees;
        self
    }
    pub fn font_size(mut self, px: f64) -> Self {
        self.size = Some(px);
        self
    }
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }
    pub fn background(mut self, fill: impl Into<Color>) -> Self {
        self.background = Some(fill.into());
        self
    }
    pub fn layer(self) -> Layer {
        Layer::new(Bounds::empty(), move |area| {
            let p = area.project(self.at);
            if !area.rect.contains(p) {
                return Ok(());
            }
            let fs = self.size.unwrap_or(area.theme.font_size + 1.);
            let w = text_width(&self.text, fs);
            let left = match self.anchor {
                Anchor::Start => 0.,
                Anchor::Middle => w / 2.,
                Anchor::End => w,
            };
            let x = (p.0 + self.offset.0)
                .max(area.rect.x + left + 5.)
                .min(area.rect.right() - w + left - 5.);
            let y = (p.1 + self.offset.1)
                .max(area.rect.y + fs + 4.)
                .min(area.rect.bottom() - 6.);
            if self.arrow {
                let origin = (x - left + w / 2., y - fs * 0.35);
                let (dx, dy) = (p.0 - origin.0, p.1 - origin.1);
                // Stop the stem at the text box, even without a background fill.
                let start = ((w * 0.5 + 3.) / dx.abs()).min(fs * 0.74 / dy.abs());
                if start < 1. {
                    area.canvas.arrow(
                        (origin.0 + dx * start, origin.1 + dy * start),
                        p,
                        Paint::stroke(area.style.color, 1.3),
                        6.,
                    );
                }
            }
            if let Some(bg) = self.background {
                area.canvas.rounded_rect(
                    Rect::new(x - left - 4., y - fs - 3., w + 8., fs + 8.),
                    3.,
                    Paint::fill(bg),
                );
            }
            area.canvas.text(
                Text::new((x, y), &self.text, area.style.color, fs)
                    .math(self.math)
                    .anchor(self.anchor)
                    .rotate(self.rotation),
            );
            Ok(())
        })
        .z_index(10)
    }
}
