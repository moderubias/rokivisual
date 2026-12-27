//! Send large solid line and scatter layers directly to the same tiny-skia
//! rasterizer used by resvg. Text, math and unsupported marks keep the SVG path.
use crate::export::tree;
use resvg::tiny_skia as sk;
use rokivisual_core::*;

enum Pass<'a> {
    Svg(Canvas),
    Geometry(&'a Canvas, Rect),
}

fn supported(c: &Canvas) -> bool {
    let mut count = 0usize;
    for node in &c.0 {
        let Node::Shape {
            geometry, paint, ..
        } = node
        else {
            return false;
        };
        if paint.opacity != 1. || paint.dash != Dash::Solid {
            return false;
        }
        match geometry {
            Geometry::Symbol {
                marker: Marker::Circle,
                ..
            } => count += 1,
            Geometry::Path {
                parts,
                closed: false,
            } if paint.fill == Color::None => {
                count += parts.iter().map(Vec::len).sum::<usize>();
            }
            _ => return false,
        }
    }
    count >= 512
}

fn has_dense(c: &Canvas) -> bool {
    c.0.iter().any(|n| match n {
        Node::Group(Group::Series(_), inner) => supported(inner),
        Node::Group(_, inner) => has_dense(inner),
        _ => false,
    })
}

fn append<'a>(passes: &mut Vec<Pass<'a>>, node: Node) {
    if let Some(Pass::Svg(canvas)) = passes.last_mut() {
        canvas.0.push(node);
    } else {
        passes.push(Pass::Svg(Canvas(vec![node])));
    }
}

fn batches(canvas: &Canvas, clip: Rect) -> Vec<Pass<'_>> {
    let mut passes = Vec::new();
    for node in &canvas.0 {
        let Node::Group(group, inner) = node else {
            append(&mut passes, node.clone());
            continue;
        };
        let clip = if let Group::Clip(r) | Group::Viewport { rect: r, .. } = group {
            let (x, y) = (clip.x.max(r.x), clip.y.max(r.y));
            Rect::new(
                x,
                y,
                clip.right().min(r.right()) - x,
                clip.bottom().min(r.bottom()) - y,
            )
        } else {
            clip
        };
        if clip.w <= 0. || clip.h <= 0. {
            continue;
        }
        if matches!(group, Group::Series(_)) && supported(inner) {
            passes.push(Pass::Geometry(inner, clip));
        } else {
            for pass in batches(inner, clip) {
                match pass {
                    Pass::Svg(nodes) => append(&mut passes, Node::Group(group.clone(), nodes)),
                    other => passes.push(other),
                }
            }
        }
    }
    passes
}

pub(crate) fn render(
    scene: &Scene,
    image: &mut sk::Pixmap,
    transform: sk::Transform,
) -> Result<()> {
    if !has_dense(&scene.canvas) {
        resvg::render(&tree(scene)?, transform, &mut image.as_mut());
        return Ok(());
    }
    scene.validate()?;
    let full = Rect::new(0., 0., scene.width as f64, scene.height as f64);
    for pass in batches(&scene.canvas, full) {
        match pass {
            Pass::Svg(canvas) => {
                let sub = Scene {
                    width: scene.width,
                    height: scene.height,
                    title: String::new(),
                    description: String::new(),
                    canvas,
                };
                resvg::render(&tree(&sub)?, transform, &mut image.as_mut());
            }
            Pass::Geometry(canvas, clip) => {
                let mut mask =
                    sk::Mask::new(image.width(), image.height()).ok_or(Error::TooSmall)?;
                let clip =
                    sk::Rect::from_xywh(clip.x as f32, clip.y as f32, clip.w as f32, clip.h as f32)
                        .ok_or(Error::InvalidRange)?;
                mask.fill_path(
                    &sk::PathBuilder::from_rect(clip),
                    sk::FillRule::Winding,
                    true,
                    transform,
                );
                for node in &canvas.0 {
                    let Node::Shape {
                        geometry, paint, ..
                    } = node
                    else {
                        continue;
                    };
                    let path = match geometry {
                        Geometry::Path { parts, .. } => {
                            let mut builder = sk::PathBuilder::new();
                            for part in parts {
                                if let Some((&(x, y), rest)) = part.split_first() {
                                    builder.move_to(x as f32, y as f32);
                                    for &(x, y) in rest {
                                        builder.line_to(x as f32, y as f32);
                                    }
                                }
                            }
                            builder.finish()
                        }
                        Geometry::Symbol {
                            at: (x, y), radius, ..
                        } => sk::PathBuilder::from_circle(*x as f32, *y as f32, *radius as f32),
                        _ => None,
                    };
                    let Some(path) = path else { continue };
                    let mut style = sk::Paint::default();
                    if let Color::Rgb(r, g, b) = paint.fill {
                        style.set_color_rgba8(r, g, b, 255);
                        image.fill_path(
                            &path,
                            &style,
                            sk::FillRule::Winding,
                            transform,
                            Some(&mask),
                        );
                    }
                    if let Color::Rgb(r, g, b) = paint.stroke
                        && paint.width > 0.
                    {
                        style.set_color_rgba8(r, g, b, 255);
                        let stroke = sk::Stroke {
                            width: paint.width as f32,
                            line_cap: sk::LineCap::Round,
                            line_join: sk::LineJoin::Round,
                            ..Default::default()
                        };
                        image.stroke_path(&path, &style, &stroke, transform, Some(&mask));
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_pass_preserves_nested_clips_geometry_and_paint_order() -> Result<()> {
        let mut canvas = Canvas::default();
        let full = Rect::new(0., 0., 240., 140.);
        canvas.rect(full, Paint::fill(Color::WHITE));
        canvas.group(Group::Clip(Rect::new(10., 10., 220., 120.)), |c| {
            c.group(Group::Clip(Rect::new(15., 0., 210., 140.)), |c| {
                c.group(Group::Series(0), |c| {
                    c.polyline(
                        (0..600)
                            .map(|i| {
                                let x = i as f64 / 2.;
                                (x, (x / 14.).sin() * 70. + 70.)
                            })
                            .collect(),
                        Paint::stroke("#00aaaa", 2.),
                    );
                    Ok(())
                })?;
                c.rect(Rect::new(100., 55., 60., 20.), Paint::fill("#cccccc"));
                c.group(Group::Series(1), |c| {
                    for y in 0..18 {
                        for x in 0..30 {
                            c.circle((x as f64 * 8., y as f64 * 8.), 2., Paint::fill("#5511cc"));
                        }
                    }
                    Ok(())
                })
            })
        })?;
        canvas.rect(Rect::new(104., 18., 22., 104.), Paint::fill("#00bb00"));
        let scene = Scene {
            width: 240,
            height: 140,
            title: String::new(),
            description: String::new(),
            canvas,
        };
        let mut direct = sk::Pixmap::new(480, 280).unwrap();
        let mut reference = direct.clone();
        let ts = sk::Transform::from_scale(2., 2.);
        render(&scene, &mut direct, ts)?;
        resvg::render(&tree(&scene)?, ts, &mut reference.as_mut());
        // SVG coordinates are rounded to 0.001px. Allow the resulting edge antialiasing difference.
        let total: f64 = direct
            .data()
            .iter()
            .zip(reference.data())
            .map(|(&a, &b)| a.abs_diff(b) as f64)
            .sum();
        assert!(total / (direct.data().len() as f64) < 0.25);
        assert_eq!(direct.pixel(228, 140), reference.pixel(228, 140));
        Ok(())
    }
}
