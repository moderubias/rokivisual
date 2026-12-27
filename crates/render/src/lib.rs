#![doc = include_str!("../README.md")]
//! SVG, standalone HTML, PNG and PDF rendering for Rokivisual.
#![forbid(unsafe_code)]
mod html;
mod svg;
pub use html::Html;
pub use svg::Svg;

#[cfg(any(feature = "png", feature = "pdf", feature = "gif"))]
mod export;
#[cfg(feature = "pdf")]
pub use export::Pdf;
#[cfg(feature = "png")]
pub use export::Png;

#[cfg(feature = "math")]
mod math;

mod animation;
pub use animation::Animation;

#[cfg(any(feature = "png", feature = "gif"))]
mod dense;

#[cfg(feature = "raster")]
mod bitmap;
#[cfg(feature = "raster")]
pub use bitmap::{Bitmap, BitmapFormat};
#[cfg(any(feature = "postscript", feature = "video"))]
mod convert;
#[cfg(feature = "postscript")]
pub use convert::PostScript;
#[cfg(feature = "video")]
pub use convert::VideoFormat;
