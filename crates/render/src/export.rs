use crate::Svg;
use resvg::usvg;
use rokivisual_core::{Backend, Error, Result, Scene};
use std::sync::{Arc, OnceLock};

pub(crate) fn tree(scene: &Scene) -> Result<usvg::Tree> {
    // System font discovery can dominate a batch of small plots.
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    let db = FONTS.get_or_init(|| {
        let mut fonts = usvg::fontdb::Database::new();
        fonts.load_system_fonts();
        if fonts
            .faces()
            .any(|f| f.families.iter().any(|(s, _)| s == "DejaVu Sans"))
        {
            fonts.set_sans_serif_family("DejaVu Sans");
            fonts.set_serif_family("DejaVu Serif");
        }
        Arc::new(fonts)
    });
    let options = usvg::Options {
        fontdb: db.clone(),
        ..Default::default()
    };
    usvg::Tree::from_str(&Svg.render(scene)?, &options).map_err(|e| Error::Backend(e.to_string()))
}

#[cfg(feature = "png")]
pub struct Png {
    pub scale: f64,
}
#[cfg(feature = "png")]
impl Default for Png {
    fn default() -> Self {
        Self { scale: 1. }
    }
}

#[cfg(feature = "png")]
impl Backend for Png {
    type Output = Vec<u8>;
    fn render(&self, scene: &Scene) -> Result<Vec<u8>> {
        let image = raster(scene, self.scale)?;
        let ppm = (96. * self.scale / 0.0254).round() as u32;
        let mut bytes = Vec::new();
        let mut encoder = png_codec::Encoder::new(&mut bytes, image.width(), image.height());
        encoder.set_color(png_codec::ColorType::Rgba);
        encoder.set_depth(png_codec::BitDepth::Eight);
        encoder.set_compression(png_codec::Compression::Default);
        encoder.set_filter(png_codec::FilterType::NoFilter);
        encoder.set_pixel_dims(Some(png_codec::PixelDimensions {
            xppu: ppm,
            yppu: ppm,
            unit: png_codec::Unit::Meter,
        }));
        let error = |e: png_codec::EncodingError| Error::Backend(e.to_string());
        let rgba = straight_alpha(image);
        let mut writer = encoder.write_header().map_err(error)?;
        writer.write_image_data(&rgba).map_err(error)?;
        writer.finish().map_err(error)?;
        Ok(bytes)
    }
}

/// Vector PDF with embedded text. Adjust dpi to set the physical page size.
#[cfg(feature = "pdf")]
pub struct Pdf {
    pub dpi: f32,
}
#[cfg(feature = "pdf")]
impl Default for Pdf {
    fn default() -> Self {
        Self { dpi: 96. }
    }
}

#[cfg(feature = "pdf")]
impl Backend for Pdf {
    type Output = Vec<u8>;
    fn render(&self, scene: &Scene) -> Result<Vec<u8>> {
        if !(self.dpi > 0. && self.dpi.is_finite()) {
            return Err(Error::invalid("expected a positive PDF resolution"));
        }
        svg2pdf::to_pdf(
            &tree(scene)?,
            svg2pdf::ConversionOptions::default(),
            svg2pdf::PageOptions { dpi: self.dpi },
        )
        .map_err(|e| Error::Backend(e.to_string()))
    }
}

#[cfg(any(feature = "png", feature = "gif"))]
pub(crate) fn raster(scene: &Scene, scale: f64) -> Result<resvg::tiny_skia::Pixmap> {
    use resvg::tiny_skia::{Pixmap, Transform};
    let w = (scene.width as f64 * scale).round();
    let h = (scene.height as f64 * scale).round();
    if !(w >= 1. && h >= 1. && w * h <= 100_000_000.) {
        return Err(Error::invalid(
            "Raster output needs positive dimensions and at most 100 megapixels",
        ));
    }
    let mut image = Pixmap::new(w as u32, h as u32)
        .ok_or_else(|| Error::Backend("cannot allocate image".into()))?;
    crate::dense::render(
        scene,
        &mut image,
        Transform::from_scale(scale as f32, scale as f32),
    )?;
    Ok(image)
}

#[cfg(feature = "png")]
pub(crate) fn straight_alpha(image: resvg::tiny_skia::Pixmap) -> Vec<u8> {
    // Convert the owned premultiplied pixmap in place, avoiding a second large buffer.
    let mut rgba = image.take();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = pixel[3] as u16;
        if alpha > 0 && alpha < 255 {
            for channel in &mut pixel[..3] {
                *channel = ((u16::from(*channel) * 255 + alpha / 2) / alpha) as u8;
            }
        }
    }
    rgba
}

#[cfg(any(feature = "gif", feature = "raster", feature = "video"))]
pub(crate) fn on_white(image: resvg::tiny_skia::Pixmap) -> Vec<u8> {
    let mut rgba = image.take();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let bg = 255 - pixel[3];
        for channel in &mut pixel[..3] {
            *channel = channel.saturating_add(bg);
        }
        pixel[3] = 255;
    }
    rgba
}
