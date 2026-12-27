use crate::{Bounds, Key, Layer};
use rokivisual_core::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub left: f64,
    pub right: f64,
    pub base: f64,
    pub end: f64,
    pub color: Option<Color>,
}
impl Bar {
    pub fn new(left: f64, right: f64, base: f64, end: f64) -> Self {
        Self {
            left,
            right,
            base,
            end,
            color: None,
        }
    }
    pub fn centered(center: f64, width: f64, base: f64, end: f64) -> Self {
        Self::new(center - width / 2., center + width / 2., base, end)
    }
    pub fn color(mut self, c: impl Into<Color>) -> Self {
        self.color = Some(c.into());
        self
    }
}

pub fn bars(rects: Vec<Bar>, horizontal: bool) -> Result<Layer> {
    let point = move |x, y| if horizontal { (y, x) } else { (x, y) };
    let valid = |bar: &Bar| {
        [bar.left, bar.right, bar.base, bar.end]
            .iter()
            .all(|v| v.is_finite())
    };
    let mut bounds = Bounds::empty();
    for bar in rects.iter().filter(|b| valid(b)) {
        if bar.right <= bar.left {
            return Err(Error::invalid("bar width must be positive"));
        }
        bounds.include(point(bar.left, bar.base));
        bounds.include(point(bar.right, bar.end));
    }
    if bounds.x.is_empty() {
        return Err(Error::Empty);
    }
    Ok(Layer::new(bounds, move |area| {
        let style = area.style;
        for bar in rects.iter().filter(|b| valid(b)) {
            let p = area.project(point(bar.left, bar.base));
            let q = area.project(point(bar.right, bar.end));
            let rect = Rect::between(p, q);
            let fill = bar.color.unwrap_or(style.fill);
            let paint = Paint::fill(fill).opacity(style.opacity);
            area.canvas.rect(rect, paint);
            let v = label(bar.end - bar.base, 1.);
            area.canvas.tooltip(v.clone());
            if style.value_labels {
                let fs = area.theme.font_size;
                let (at, anchor, color) = if horizontal {
                    if text_width(&v, fs) + 10. < rect.w {
                        (
                            (
                                if q.0 >= p.0 { q.0 - 6. } else { q.0 + 6. },
                                rect.center().1 + fs * 0.35,
                            ),
                            if q.0 >= p.0 {
                                Anchor::End
                            } else {
                                Anchor::Start
                            },
                            fill.contrast(),
                        )
                    } else {
                        (
                            (
                                if q.0 >= p.0 { q.0 + 4. } else { q.0 - 4. },
                                rect.center().1 + fs * 0.35,
                            ),
                            if q.0 >= p.0 {
                                Anchor::Start
                            } else {
                                Anchor::End
                            },
                            area.theme.ink,
                        )
                    }
                } else if rect.h > fs + 10. {
                    (
                        (
                            rect.center().0,
                            if q.1 < p.1 { q.1 + fs + 4. } else { q.1 - 6. },
                        ),
                        Anchor::Middle,
                        fill.contrast(),
                    )
                } else {
                    (
                        (
                            rect.center().0,
                            if q.1 < p.1 { q.1 - 5. } else { q.1 + fs + 3. },
                        ),
                        Anchor::Middle,
                        area.theme.ink,
                    )
                };
                area.canvas.label(at, v, anchor, color, fs);
            }
        }
        Ok(())
    })
    .key(Key::Patch))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BarMode {
    Grouped,
    Stacked,
    Percent,
}

/// Stack positive and negative values independently. Percent stacks use a
/// separate denominator for each side of zero.
pub fn grouped(
    count: usize,
    groups: Vec<(String, Vec<f64>)>,
    mode: BarMode,
    horizontal: bool,
) -> Result<Vec<Layer>> {
    if groups.is_empty() || count == 0 {
        return Err(Error::Empty);
    }
    let n = groups.len();
    let mut totals = vec![[0.; 2]; count];
    let mut offsets = vec![[0.; 2]; count];
    for (_, values) in &groups {
        check_len(count, values.len(), "category values")?;
        for (i, &v) in values.iter().enumerate() {
            if !v.is_finite() {
                return Err(Error::invalid("a bar group contains a nonfinite value"));
            }
            totals[i][usize::from(v < 0.)] += v.abs();
        }
    }
    groups
        .into_iter()
        .enumerate()
        .map(|(g, (name, values))| {
            let rects = values
                .into_iter()
                .enumerate()
                .map(|(i, mut v)| {
                    if mode == BarMode::Grouped {
                        let w = 0.8 / n as f64;
                        let center = i as f64 - 0.4 + w * (g as f64 + 0.5);
                        return Bar::centered(center, w * 0.92, 0., v);
                    }
                    let side = usize::from(v < 0.);
                    let start = offsets[i][side];
                    if mode == BarMode::Percent && totals[i][side] != 0. {
                        v /= totals[i][side];
                    }
                    offsets[i][side] += v;
                    Bar::centered(i as f64, 0.76, start, start + v)
                })
                .collect();
            Ok(bars(rects, horizontal)?.label(name))
        })
        .collect()
}
