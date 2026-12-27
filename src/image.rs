use crate::{Bounds, Chart, Colorbar, Layer};
use kernix::TensorInput;
use rokivisual_core::*;

#[derive(Clone)]
enum Pixels {
    Ready(Raster),
    Samples {
        values: Vec<f64>,
        width: u32,
        height: u32,
        channels: usize,
    },
}
/// A dense raster panel sourced from an RGBA buffer or a Kernix tensor.
#[derive(Clone)]
pub struct Image {
    source: Result<Pixels>,
    range: Option<Domain>,
    palette: Option<Palette>,
    smooth: bool,
    fit: bool,
    bar: bool,
}

fn image(source: Result<Pixels>) -> Chart<Image> {
    Chart::new(Image {
        source,
        range: None,
        palette: None,
        smooth: false,
        fit: true,
        bar: false,
    })
}

/// Display a packed RGBA8 buffer, without individual vector elements for each pixel.
pub fn rgba(width: u32, height: u32, data: impl Into<std::sync::Arc<[u8]>>) -> Chart<Image> {
    image(Raster::new(width, height, data).map(Pixels::Ready))
}

/// Scalar (H × W), RGB or RGBA (H × W × C) tensor in logical row order.
/// Channel values default to 0..=255. For normalized floats set `value_range(0.,1.)`.
pub fn imshow<N: Number>(t: &impl TensorInput<N>) -> Chart<Image> {
    let read = || {
        let (height, width, channels) = match *t.dims() {
            [h, w] => (h, w, 1),
            [h, w, c @ (3 | 4)] => (h, w, c),
            _ => {
                return Err(Error::invalid(
                    "expected H × W, H × W × 3, or H × W × 4 tensor",
                ));
            }
        };
        if width == 0 || height == 0 || width > u32::MAX as usize || height > u32::MAX as usize {
            return Err(Error::InvalidRange);
        }
        let mut values = Vec::new();
        let size = height
            .checked_mul(width)
            .and_then(|n| n.checked_mul(channels))
            .ok_or(Error::InvalidRange)?;
        values
            .try_reserve_exact(size)
            .map_err(|_| Error::invalid("image too large"))?;
        if let Some(slice) = t.as_c_contiguous_slice() {
            check_len(size, slice.len(), "image samples")?;
            values.extend(slice.iter().map(Number::to_f64));
        } else {
            for y in 0..height {
                for x in 0..width {
                    for c in 0..channels {
                        let p = [y, x, c];
                        values.push(t.get(&p[..t.dims().len()]).map_err(Error::Tensor)?.to_f64());
                    }
                }
            }
        }
        Ok(Pixels::Samples {
            values,
            width: width as u32,
            height: height as u32,
            channels,
        })
    };
    image(read())
}

impl Chart<Image> {
    /// Set the gradient for scalar images.
    pub fn colormap(mut self, palette: Palette) -> Self {
        self.body.palette = Some(palette);
        self
    }
    /// Set the scalar domain or the numeric range of RGB(A) channels.
    pub fn value_range(mut self, min: f64, max: f64) -> Self {
        self.body.range = Some(Domain::new(min, max));
        self
    }
    /// Request smooth interpolation instead of nearest-neighbor sampling.
    pub fn smooth(mut self, on: bool) -> Self {
        self.body.smooth = on;
        self
    }
    /// Fit within the panel when true or stretch to fill it when false.
    pub fn preserve_aspect(mut self, on: bool) -> Self {
        self.body.fit = on;
        self
    }
    /// Toggle the scalar color scale. RGB and RGBA images have no scalar scale.
    pub fn colorbar(mut self, on: bool) -> Self {
        self.body.bar = on;
        self
    }

    /// Convert to a layer behind other data, using increasing linear x/y bounds.
    pub fn image_layer(self, bounds: Bounds) -> Result<Layer> {
        if bounds.x.span() <= 0. || bounds.y.span() <= 0. {
            return Err(Error::InvalidRange);
        }
        let body = self.into_body();
        Ok(Layer::new(bounds, move |a| {
            if a.x.scale != Scale::Linear
                || a.y.scale != Scale::Linear
                || a.x.inverted
                || a.y.inverted
            {
                return Err(Error::invalid("image layers need increasing linear axes"));
            }
            let r = Rect::between(
                a.project((bounds.x.lo, bounds.y.lo)),
                a.project((bounds.x.hi, bounds.y.hi)),
            );
            a.canvas.image(r, body.pixels(a.theme)?.0, body.smooth);
            Ok(())
        })
        .z_index(-50))
    }
}
impl Image {
    fn pixels(&self, t: &Theme) -> Result<(Raster, Option<Domain>)> {
        let source = self.source.as_ref().map_err(Clone::clone)?;
        let (values, w, h, n) = match source {
            Pixels::Ready(buf) => return Ok((buf.clone(), None)),
            Pixels::Samples {
                values,
                width,
                height,
                channels,
            } => (values, *width, *height, *channels),
        };
        let d = if let Some(d) = self.range {
            if d.span() <= 0. || !d.span().is_finite() {
                return Err(Error::InvalidRange);
            }
            d
        } else if n == 1 {
            let mut range = Domain::empty();
            for &value in values {
                range.include(value);
            }
            if range.is_empty() {
                return Err(Error::Empty);
            }
            if !range.span().is_finite() {
                return Err(Error::InvalidRange);
            }
            range
        } else {
            Domain::new(0., 255.)
        };
        let fraction = |v: f64| {
            if d.span() == 0. {
                0.5
            } else {
                ((v - d.lo) / d.span()).clamp(0., 1.)
            }
        };
        let component = |v: f64| (fraction(v) * 255.).round() as u8;
        let palette = self.palette.as_ref().unwrap_or(&t.colormap);
        palette.validate()?;
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        for px in values.chunks_exact(n) {
            let color = if px.iter().any(|v| !v.is_finite()) {
                [0; 4]
            } else if n == 1 {
                match palette.sample(fraction(px[0])) {
                    Color::Rgb(r, g, b) => [r, g, b, 255],
                    _ => [0; 4],
                }
            } else {
                [
                    component(px[0]),
                    component(px[1]),
                    component(px[2]),
                    if n == 4 { component(px[3]) } else { 255 },
                ]
            };
            rgba.extend_from_slice(&color);
        }
        Ok((Raster::new(w, h, rgba)?, (n == 1).then_some(d)))
    }
}
impl Draw for Image {
    fn draw(&self, c: &mut Canvas, mut r: Rect, t: &Theme, _: Shared) -> Result<()> {
        let (pixels, d) = self.pixels(t)?;
        let fs = t.font_size;
        if self.bar {
            let d = d.ok_or_else(|| Error::invalid("colorbar requires scalar values"))?;
            r.w -= fs * 7.5;
            r.require(45., 50.)?;
            Colorbar::new(
                self.palette.as_ref().unwrap_or(&t.colormap).clone(),
                d.lo,
                d.hi,
            )
            .draw(c, Rect::new(r.right() + fs, r.y + fs, fs, r.h - 2. * fs), t)?;
        }
        if self.fit {
            let ratio = pixels.width() as f64 / pixels.height() as f64;
            let h = (r.w / ratio).min(r.h);
            r = r.inset((r.w - h * ratio) * 0.5, (r.h - h) * 0.5);
        }
        c.image(r, pixels, self.smooth);
        Ok(())
    }
}
