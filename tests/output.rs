use rokivisual::{Error, Result, prelude::*};

#[test]
fn svg_and_html_escape_untrusted_input() -> Result<()> {
    let input = "</title><script>window.injected=true</script>&\"'";
    let p = plot([1, 2, 3])
        .label(input)
        .title(input)
        .font(input)
        .description(input);
    let svg = p.svg()?;
    let doc = roxmltree::Document::parse(&svg).unwrap();
    assert_eq!(
        doc.root_element().first_element_child().unwrap().text(),
        Some(input)
    );
    assert!(!doc.descendants().any(|e| e.has_tag_name("script")));
    let html = p.html()?;
    assert_eq!(html.matches("<script>").count(), 1);
    assert!(!html.contains("<script>window.injected"));
    assert!(!html.contains("<script src="));
    Ok(())
}

#[test]
fn animation_requires_equal_frames_and_valid_rates() -> Result<()> {
    let movie = animation(4, |i| plot([1, i, 3]).size(250, 160));
    assert_eq!(movie.html()?.matches("<section").count(), 4);
    assert!(movie.frame(4).is_err());
    assert!(movie.fps(-1.).html().is_err());
    assert!(matches!(
        animation(0, |_| plot([0])).html(),
        Err(Error::Empty)
    ));
    assert!(
        animation(2, |i| plot([1]).size(320 + i as u32, 200))
            .html()
            .is_err()
    );
    Ok(())
}

#[cfg(feature = "png")]
#[test]
fn png_has_the_requested_physical_resolution() -> Result<()> {
    let c = plot([0, 5, 1]).size(480, 240);
    let png = c.png_at(1.5)?;
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 720);
    assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 360);
    assert!(c.png_at(f64::NAN).is_err());
    assert!(c.png_at(10000.).is_err());
    Ok(())
}

#[cfg(feature = "pdf")]
#[test]
fn vector_pdf_is_complete() -> Result<()> {
    let pdf = plot([1, 2]).title("Тест").pdf()?;
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(pdf.windows(5).any(|s| s == b"%%EOF"));
    Ok(())
}

#[cfg(feature = "gif")]
#[test]
fn gif_encoding_writes_header_frames_and_trailer() -> Result<()> {
    let bytes = animation(3, |i| plot([i, 3, 1]).size(250, 160))
        .fps(20.)
        .gif()?;
    assert!(bytes.starts_with(b"GIF89a"));
    assert_eq!(bytes.last(), Some(&0x3b));
    assert_eq!(
        bytes.windows(3).filter(|v| *v == [0x21, 0xf9, 4]).count(),
        3
    );
    Ok(())
}

#[cfg(feature = "math")]
#[test]
fn native_math_renders_outlines_and_reports_bad_formulas() -> Result<()> {
    let svg = plot([1, 2])
        .x_math(r"\frac{a}{b}")
        .formula((0.5, 1.5), r"e^{i\pi}+1=0")
        .svg()?;
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let equation = doc
        .descendants()
        .find(|e| e.attribute("aria-label") == Some(r"\frac{a}{b}"))
        .unwrap();
    assert!(equation.descendants().any(|e| e.has_tag_name("path")));
    assert!(plot([2, 1]).x_math(r"\frac{unclosed").svg().is_err());
    Ok(())
}

#[cfg(feature = "images")]
#[test]
fn raster_shapes_and_noncontiguous_views() -> Result<()> {
    use rokivisual::kernix::{Kahen, Order, Tensor, matrix};
    let scalar = matrix![0.,1.,2.;3.,4.,5.].unwrap();
    let picture = imshow(&scalar.transpose().unwrap()).colormap(Palette::gray());
    let expected = matrix![0.,3.;1.,4.;2.,5.].unwrap();
    assert_eq!(
        picture.svg()?,
        imshow(&expected).colormap(Palette::gray()).svg()?
    );
    let rgb = Tensor::from_vec(
        vec![255u8, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255],
        Kahen::new([2, 2, 3]).unwrap(),
        Order::C,
    )
    .unwrap();
    let img = imshow(&rgb).size(240, 240);
    let svg = img.svg()?;
    assert_eq!(svg.matches("data:image/png;base64,").count(), 1);
    assert!(rgba(1, 1, vec![0, 255, 0]).svg().is_err());
    #[cfg(feature = "png")]
    assert!(img.png()?.len() > 300);
    #[cfg(feature = "pdf")]
    assert!(img.pdf()?.windows(6).any(|p| p == b"/Image"));
    Ok(())
}

#[cfg(feature = "png")]
#[test]
fn print_settings_affect_pixels_and_physical_metadata_only() -> Result<()> {
    let c = plot([1, 4, 2]).inches(4., 3.);
    let svg = c.svg()?;
    let print = c.dpi(300.);
    assert_eq!(print.svg()?, svg);
    let png = print.png()?;
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 1200);
    assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 900);
    let i = png.windows(4).position(|w| w == b"pHYs").unwrap();
    assert_eq!(
        u32::from_be_bytes(png[i + 4..i + 8].try_into().unwrap()),
        11811
    );
    assert_eq!(png[i + 12], 1);
    Ok(())
}

#[cfg(feature = "raster")]
#[test]
fn optional_bitmap_encoders_and_quality_limits() -> Result<()> {
    use rokivisual::render::BitmapFormat::*;
    let p = plot([1, 4, 2]).size(250, 160);
    assert!(p.bitmap(Jpeg(90))?.starts_with(&[0xff, 0xd8]));
    assert!(p.bitmap(Jpeg(0)).is_err());
    assert!(p.bitmap(Bmp)?.starts_with(b"BM"));
    assert_eq!(&p.bitmap(WebP)?[8..12], b"WEBP");
    let tiff = p.bitmap(Tiff)?;
    assert!(tiff.starts_with(b"II") || tiff.starts_with(b"MM"));
    Ok(())
}
