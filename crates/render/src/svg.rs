use rokivisual_core::*;
use std::f64::consts::TAU;
use std::fmt::Write;

pub(crate) fn escape(raw: &str) -> String {
    let mut s = String::with_capacity(raw.len());
    for c in raw.chars() {
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            '\'' => s.push_str("&#39;"),
            '\t' | '\r' | '\n' => s.push(' '),
            '\0'..='\x1f' | '\u{fffe}' | '\u{ffff}' => s.push('\u{fffd}'),
            _ => s.push(c),
        }
    }
    s
}

/// Pure SVG, without scripts or external resources.
pub struct Svg;
impl Backend for Svg {
    type Output = String;
    fn render(&self, scene: &Scene) -> Result<String> {
        scene.validate()?;
        let (w, h) = (scene.width, scene.height);
        let mut out = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" role="img">"#
        );
        if !scene.title.is_empty() {
            write!(out, "<title>{}</title>", escape(&scene.title)).unwrap();
        }
        if !scene.description.is_empty() {
            write!(out, "<desc>{}</desc>", escape(&scene.description)).unwrap();
        }
        nodes(&mut out, &scene.canvas)?;
        out.push_str("</svg>");
        Ok(out)
    }
}

fn scale(s: Scale) -> String {
    match s {
        Scale::Linear => "linear".into(),
        Scale::Log10 => "log10".into(),
        Scale::Log2 => "log2".into(),
        Scale::Ln => "ln".into(),
        Scale::Sqrt => "sqrt".into(),
        Scale::SymLog(t) => format!("sym:{t}"),
    }
}

/// Move repeated marker style attributes onto a group. Keep opacity on
/// individual shapes, since overlapping translucent points must accumulate.
fn shared_paint(c: &Canvas) -> Option<Paint> {
    if c.0.len() < 8 {
        return None;
    }
    let Node::Shape { paint, .. } = &c.0[0] else {
        return None;
    };
    if paint.opacity != 1. {
        return None;
    }
    c.0.iter()
        .all(|n| {
            matches!(n,Node::Shape{
        geometry:Geometry::Symbol{marker:Marker::Circle,..},paint:p,..} if p==paint)
        })
        .then_some(*paint)
}

fn nodes(out: &mut String, canvas: &Canvas) -> Result<()> {
    let common = shared_paint(canvas);
    if let Some(paint) = common {
        out.push_str("<g");
        draw_paint(out, paint);
        out.push('>');
    }
    for node in &canvas.0 {
        match node {
            Node::Image {
                rect,
                image,
                smooth,
            } => {
                #[cfg(feature = "images")]
                raster(out, *rect, image, *smooth)?;
                #[cfg(not(feature = "images"))]
                {
                    let _ = (rect, image, smooth);
                    return Err(Error::Backend(
                        "embedded rasters require the images feature".into(),
                    ));
                }
            }
            Node::Group(group, inner) => {
                let mut end = "</g>";
                match group {
                    Group::Panel => out.push_str(r#"<g class="rv-panel">"#),
                    Group::Font(f) => write!(out, r#"<g font-family="{}">"#, escape(f)).unwrap(),
                    Group::Series(i) => write!(out, r#"<g data-series="{i}">"#).unwrap(),
                    Group::Legend(i) => write!(out, r#"<g data-legend="{i}">"#).unwrap(),
                    Group::Clip(rect) | Group::Viewport { rect, .. } => {
                        let Rect { x, y, w, h } = *rect;
                        write!(out,r#"<svg x="{x}" y="{y}" width="{w}" height="{h}" viewBox="{x} {y} {w} {h}" overflow="hidden""#).unwrap();
                        if let Group::Viewport {
                            bounds: [a, b, c, d],
                            x,
                            y,
                            right,
                            shared_x,
                            utc,
                            ..
                        } = group
                        {
                            write!(
                                out,
                                r#" data-domain="{a} {b} {c} {d}" data-scales="{} {}""#,
                                scale(*x),
                                scale(*y)
                            )
                            .unwrap();
                            if let Some((s, lo, hi)) = right {
                                write!(out, r#" data-right="{} {lo} {hi}""#, scale(*s)).unwrap();
                            }
                            if *shared_x {
                                out.push_str(r#" data-share-x="true""#);
                            }
                            if *utc {
                                out.push_str(r#" data-utc="true""#);
                            }
                        }
                        out.push('>');
                        end = "</svg>";
                    }
                }
                nodes(out, inner)?;
                out.push_str(end);
            }
            Node::Shape {
                geometry,
                paint,
                tooltip,
            } => {
                let mut paint = *paint;
                let tag = match geometry {
                    Geometry::Path { parts, closed } => {
                        out.push_str("<path d=\"");
                        for part in parts {
                            for (i, (x, y)) in part.iter().enumerate() {
                                let op = if i == 0 { 'M' } else { 'L' };
                                write!(out, "{op}{x:.3} {y:.3}").unwrap();
                            }
                            if *closed && !part.is_empty() {
                                out.push('Z');
                            }
                        }
                        out.push('"');
                        "path"
                    }
                    Geometry::Rect(r, rad) => {
                        write!(
                            out,
                            r#"<rect x="{:.4}" y="{:.4}" width="{:.4}" height="{:.4}""#,
                            r.x, r.y, r.w, r.h
                        )
                        .unwrap();
                        if *rad > 0. {
                            write!(out, r#" rx="{rad}""#).unwrap();
                        }
                        "rect"
                    }
                    Geometry::Symbol {
                        at: (x, y),
                        marker,
                        radius: r,
                        rotation,
                    } => {
                        if *marker == Marker::Circle {
                            write!(out, r#"<circle cx="{x:.3}" cy="{y:.3}" r="{r}""#).unwrap();
                            "circle"
                        } else {
                            out.push_str("<path d=\"");
                            match marker {
                                Marker::Plus | Marker::Cross => {
                                    if paint.fill != Color::None {
                                        paint.stroke = paint.fill;
                                        paint.fill = Color::None;
                                    }
                                    paint.width = paint.width.max(r * 0.36);
                                    write!(out, "M-{r} 0H{r}M0 -{r}V{r}").unwrap();
                                }
                                Marker::Square => {
                                    write!(out, "M-{r} -{r}H{r}V{r}H-{r}Z").unwrap();
                                }
                                _ => {
                                    let n = match marker {
                                        Marker::Triangle => 3,
                                        Marker::Star => 10,
                                        _ => 4,
                                    };
                                    for i in 0..n {
                                        let a = TAU * (i as f64 / n as f64);
                                        let f = if *marker == Marker::Star && i % 2 == 1 {
                                            0.45
                                        } else {
                                            1.
                                        };
                                        write!(
                                            out,
                                            "{}{:.3} {:.3}",
                                            if i == 0 { 'M' } else { 'L' },
                                            r * f * a.sin(),
                                            -r * f * a.cos()
                                        )
                                        .unwrap();
                                    }
                                    out.push('Z');
                                }
                            }
                            let rot = rotation + if *marker == Marker::Cross { 45. } else { 0. };
                            write!(
                                out,
                                r#"" transform="translate({x:.3} {y:.3}) rotate({rot:.3})""#
                            )
                            .unwrap();
                            "path"
                        }
                    }
                };
                if common.is_none() {
                    draw_paint(out, paint);
                }
                if let Some(tip) = tooltip {
                    write!(out, "><title>{}</title></{tag}>", escape(tip)).unwrap();
                } else {
                    out.push_str("/>");
                }
            }
            Node::Text(t) if t.math => {
                #[cfg(feature = "math")]
                crate::math::formula(out, t)?;
                #[cfg(not(feature = "math"))]
                return Err(Error::Backend(
                    "LaTeX labels require the math feature".into(),
                ));
            }
            Node::Text(t) => {
                let (x, y) = t.point;
                let anchor = match t.anchor {
                    Anchor::Start => "start",
                    Anchor::Middle => "middle",
                    Anchor::End => "end",
                };
                write!(out,r#"<text x="{x:.3}" y="{y:.3}" text-anchor="{anchor}" fill="{}" font-size="{}""#,t.color,t.size).unwrap();
                if t.bold {
                    out.push_str(r#" font-weight="bold""#);
                }
                if t.italic {
                    out.push_str(r#" font-style="italic""#);
                }
                if t.rotation != 0. {
                    write!(out, r#" transform="rotate({} {x:.3} {y:.3})""#, t.rotation).unwrap();
                }
                write!(out, ">{}</text>", escape(&t.value)).unwrap();
            }
        }
    }
    if common.is_some() {
        out.push_str("</g>");
    }
    Ok(())
}

fn draw_paint(out: &mut String, paint: Paint) {
    write!(out, r#" fill="{}""#, paint.fill).unwrap();
    if paint.stroke != Color::None && paint.width > 0. {
        write!(
            out,
            r#" stroke="{}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round""#,
            paint.stroke, paint.width
        )
        .unwrap();
        match paint.dash {
            Dash::Solid => (),
            Dash::Dashed => out.push_str(r#" stroke-dasharray="7 5""#),
            Dash::Dotted => out.push_str(r#" stroke-dasharray="1 4""#),
            Dash::DashDot => out.push_str(r#" stroke-dasharray="7 4 1 4""#),
            Dash::Custom(a, b) => write!(out, r#" stroke-dasharray="{a} {b}""#).unwrap(),
        }
    }
    if paint.opacity != 1. {
        write!(out, r#" opacity="{}""#, paint.opacity).unwrap();
    }
}

#[cfg(feature = "images")]
fn raster(out: &mut String, r: Rect, image: &Raster, smooth: bool) -> Result<()> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let mut bytes = Vec::new();
    let mut encoder = png_codec::Encoder::new(&mut bytes, image.width(), image.height());
    encoder.set_color(png_codec::ColorType::Rgba);
    encoder.set_depth(png_codec::BitDepth::Eight);
    let error = |e: png_codec::EncodingError| Error::Backend(e.to_string());
    let mut writer = encoder.write_header().map_err(error)?;
    writer.write_image_data(image.rgba()).map_err(error)?;
    writer.finish().map_err(error)?;
    let method = if smooth {
        "optimizeQuality"
    } else {
        "optimizeSpeed"
    };
    write!(out,r#"<image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none" image-rendering="{method}" xmlns:xlink="http://www.w3.org/1999/xlink" xlink:href="data:image/png;base64,"#,r.x,r.y,r.w,r.h).unwrap();
    STANDARD.encode_string(bytes, out);
    out.push_str(r#""/>"#);
    Ok(())
}
