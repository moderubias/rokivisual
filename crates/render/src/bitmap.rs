use crate::export::{on_white, raster, straight_alpha};
use image::ImageEncoder;
use rokivisual_core::{Backend, Error, Result, Scene};
use std::io::Cursor;

/// JPEG quality is 1..=100. Other formats are lossless.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BitmapFormat {
    Jpeg(u8),
    Tiff,
    WebP,
    Bmp,
}
pub struct Bitmap {
    pub format: BitmapFormat,
    pub scale: f64,
}

impl Backend for Bitmap {
    type Output = Vec<u8>;
    fn render(&self, scene: &Scene) -> Result<Vec<u8>> {
        let image = raster(scene, self.scale)?;
        let (w, h) = (image.width(), image.height());
        let mut out = Cursor::new(Vec::new());
        let rgba = image::ExtendedColorType::Rgba8;
        match self.format {
            BitmapFormat::Jpeg(quality) => {
                if !(1..=100).contains(&quality) || w > u16::MAX as u32 || h > u16::MAX as u32 {
                    return Err(Error::invalid(
                        "JPEG requires quality 1..=100 and dimensions up to 65535",
                    ));
                }
                let mut pixels = on_white(image);
                let n = pixels.len() / 4;
                for i in 0..n {
                    pixels.copy_within(4 * i..4 * i + 3, 3 * i);
                }
                let mut encoder =
                    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
                encoder.set_pixel_density(image::codecs::jpeg::PixelDensity::dpi(
                    (96. * self.scale).round() as u16,
                ));
                encoder.write_image(&pixels[..n * 3], w, h, image::ExtendedColorType::Rgb8)
            }
            BitmapFormat::Tiff => {
                use tiff::{
                    encoder::{Compression, Rational, TiffEncoder, colortype::RGB8},
                    tags::{ExtraSamples, ResolutionUnit},
                };
                let err = |e: tiff::TiffError| Error::Backend(e.to_string());
                let mut encoder = TiffEncoder::new(&mut out)
                    .map_err(err)?
                    .with_compression(Compression::Deflate(Default::default()));
                let mut page = encoder.new_image::<RGB8>(w, h).map_err(err)?;
                page.extra_samples(&[ExtraSamples::UnassociatedAlpha])
                    .map_err(err)?;
                page.resolution(
                    ResolutionUnit::Inch,
                    Rational {
                        n: (96. * self.scale * 1000.).round() as u32,
                        d: 1000,
                    },
                );
                page.write_data(&straight_alpha(image)).map_err(err)?;
                return Ok(out.into_inner());
            }
            BitmapFormat::WebP => image::codecs::webp::WebPEncoder::new_lossless(&mut out)
                .write_image(&straight_alpha(image), w, h, rgba),
            BitmapFormat::Bmp => image::codecs::bmp::BmpEncoder::new(&mut out).write_image(
                &straight_alpha(image),
                w,
                h,
                rgba,
            ),
        }
        .map_err(|e| Error::Backend(e.to_string()))?;
        Ok(out.into_inner())
    }
}
