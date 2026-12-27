use crate::{Cartesian, Key};
use rokivisual_core::*;

pub(crate) struct Ticks {
    pub map: Mapping,
    pub ticks: Vec<(f64, String)>,
    pub width: f64,
    pub height: f64,
}

impl Ticks {
    fn new(axis: &Axis, range: Domain, span: f64, horizontal: bool, fs: f64) -> Result<Self> {
        let map = axis.mapping(range)?;
        let spacing = if horizontal { fs * 6.6 } else { fs * 3.6 };
        let count = ((span / spacing).round() as usize).clamp(if horizontal { 2 } else { 4 }, 20);
        let mut ticks = axis.locate(map, count)?;
        let angle = axis.rotation.to_radians();
        let (s, c) = (angle.sin().abs(), angle.cos().abs());
        let mut width = 0.0f64;
        let mut height = 0.0f64;
        if axis.show_labels {
            for (_, label) in &ticks {
                let len = text_width(label, fs);
                width = width.max(len * c + fs * s);
                height = height.max(len * s + fs * c);
            }
            // Preserve all explicit locations, but avoid collisions by thinning the text.
            let space = if horizontal {
                width + fs
            } else {
                height + fs * 0.5
            };
            let mut last = None;
            for (p, label) in &mut ticks {
                if last.is_some_and(|prev: f64| (*p - prev).abs() * span < space) {
                    label.clear();
                } else {
                    last = Some(*p);
                }
            }
        }
        Ok(Self {
            map,
            ticks,
            width,
            height,
        })
    }
}

pub(crate) struct Layout {
    pub rect: Rect,
    pub x: Ticks,
    pub y: Ticks,
    pub right: Option<Ticks>,
    legend: Vec<(usize, Point)>,
    legend_box: Rect,
}

impl Layout {
    pub fn new(chart: &Cartesian, outer: Rect, theme: &Theme, shared: Shared) -> Result<Self> {
        let (dx, dy, dy2) = chart.domains()?;
        let fs = theme.font_size;
        let mut left = fs * 1.35;
        let mut right = fs * 1.6;
        let mut top = fs * 1.4;
        let mut bottom = fs * 1.25;

        let mut legend = Vec::new();
        let mut legend_box = Rect::default();
        if chart.legend != Legend::Hidden {
            let horizontal = matches!(chart.legend, Legend::Top | Legend::Bottom);
            let mut col = 0.;
            let mut row = 0.;
            let row_h = fs * 1.95;
            let mut widest = 0.0f64;
            for (i, layer) in chart
                .layers
                .iter()
                .enumerate()
                .filter(|(_, l)| !l.style.label.is_empty())
            {
                let w = text_width(&layer.style.label, fs) + fs * 3.75;
                if !legend.is_empty() && (!horizontal || col + w > outer.w - 2. * fs) {
                    row += row_h;
                    col = 0.;
                }
                legend.push((i, (col + fs, row + row_h / 2.)));
                col += w;
                widest = widest.max(col);
            }
            if !legend.is_empty() {
                legend_box = Rect::new(outer.x + fs, outer.y + fs * 0.45, widest, row + row_h);
                match chart.legend {
                    Legend::Top => top += legend_box.h,
                    Legend::Bottom => {
                        bottom += legend_box.h;
                        legend_box.y = outer.bottom() - legend_box.h - fs * 0.5;
                    }
                    Legend::Right => {
                        right += widest;
                        legend_box.x = outer.right() - widest;
                        legend_box.y += top;
                    }
                    _ => (),
                }
                if widest > outer.w || legend_box.h > outer.h {
                    return Err(Error::TooSmall);
                }
            }
        }
        let label_space = |axis: &Axis| {
            if axis.visible && !axis.label.is_empty() {
                fs * 1.95
            } else {
                0.
            }
        };
        bottom += label_space(&chart.x);
        left += label_space(&chart.y);
        if chart.colorbar.is_some() {
            right += fs * 6.;
        }
        let height = outer.h - top - bottom - fs * 2.;
        let y = Ticks::new(
            &chart.y,
            shared.y.map(Domain::from).unwrap_or(dy),
            height,
            false,
            fs,
        )?;
        if y.width > 0. {
            left += y.width + fs * 0.8;
        }
        let y2 = if dy2.is_empty() {
            None
        } else {
            let axis = &chart.right;
            let r = Ticks::new(axis, dy2, height, false, fs)?;
            right += r.width + fs * 0.8 + label_space(axis);
            Some(r)
        };
        let width = outer.w - left - right;
        let x = Ticks::new(
            &chart.x,
            shared.x.map(Domain::from).unwrap_or(dx),
            width,
            true,
            fs,
        )?;
        if x.height > 0. {
            bottom += x.height + fs * 0.9;
            if chart.x.rotation == 0. {
                left = left.max(x.width / 2. + fs);
                right = right.max(x.width / 2. + fs);
            } else if chart.x.rotation < 0. {
                left = left.max(x.width + fs);
            } else {
                right = right.max(x.width + fs);
            }
        }
        left = left.max(shared.left.unwrap_or(0.));
        right = right.max(shared.right.unwrap_or(0.));
        top = top.max(shared.top.unwrap_or(0.));
        bottom = bottom.max(shared.bottom.unwrap_or(0.));
        let mut rect = Rect::new(
            outer.x + left,
            outer.y + top,
            outer.w - left - right,
            outer.h - top - bottom,
        );
        rect.require(64., 42.)?;
        if let Some(ratio) = chart.aspect {
            if ratio <= 0. || !ratio.is_finite() {
                return Err(Error::invalid("aspect ratio must be positive"));
            }
            let h = (rect.w / ratio).min(rect.h);
            let w = h * ratio;
            rect = rect.inset((rect.w - w) * 0.5, (rect.h - h) * 0.5);
            rect.require(20., 20.)?;
        }
        if chart.legend == Legend::Inside {
            legend_box.x = rect.x + fs * 0.5;
            legend_box.y = rect.y + fs * 0.5;
            if legend_box.w > rect.w || legend_box.h > rect.h {
                return Err(Error::TooSmall);
            }
        }
        Ok(Self {
            rect,
            x,
            y,
            right: y2,
            legend,
            legend_box,
        })
    }

    pub fn legend(&self, canvas: &mut Canvas, chart: &Cartesian, theme: &Theme) -> Result<()> {
        let fs = theme.font_size;
        if chart.legend == Legend::Inside && !self.legend.is_empty() {
            canvas.rounded_rect(self.legend_box, 4., Paint::fill(theme.panel).opacity(0.93));
        }
        for &(i, (x, y)) in &self.legend {
            let layer = &chart.layers[i];
            let id = chart.group(i);
            let style = layer.style.resolve(theme, id)?;
            let (x, y) = (x + self.legend_box.x, y + self.legend_box.y);
            canvas.group(Group::Legend(id), |c| {
                match layer.key {
                    Key::Line => c.line((x - fs * 0.67, y), (x + fs * 0.67, y), style.stroke()),
                    Key::Dot => c.symbol(
                        (x, y),
                        style.marker.unwrap_or(Marker::Circle),
                        fs * 0.4,
                        Paint::fill(style.fill),
                    ),
                    Key::Patch => c.rect(
                        Rect::new(x - fs * 0.52, y - fs * 0.4, fs * 1.04, fs * 0.8),
                        Paint::fill(style.fill),
                    ),
                }
                c.label(
                    (x + fs, y + fs * 0.34),
                    &layer.style.label,
                    Anchor::Start,
                    theme.ink,
                    fs,
                );
                Ok(())
            })?;
        }
        Ok(())
    }
}
