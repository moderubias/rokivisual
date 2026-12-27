use crate::{
    Layer, PlotArea,
    layout::{Layout, Ticks},
};
use rokivisual_core::*;

#[derive(Clone)]
pub struct Colorbar {
    pub palette: Palette,
    pub range: Domain,
    pub label: String,
}
impl Colorbar {
    pub fn new(palette: Palette, lo: f64, hi: f64) -> Self {
        Self {
            palette,
            range: Domain::new(lo, hi),
            label: String::new(),
        }
    }
    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.label = text.into();
        self
    }
    pub fn draw(&self, c: &mut Canvas, r: Rect, theme: &Theme) -> Result<()> {
        self.palette.validate()?;
        if self.range.is_empty() || !self.range.span().is_finite() {
            return Err(Error::InvalidRange);
        }
        let fs = theme.font_size;
        let x = r.x;
        let h = r.h / 128.;
        for i in 0..128 {
            c.rect(
                Rect::new(x, r.y + i as f64 * h, fs, h + 1.),
                Paint::fill(self.palette.sample(1. - i as f64 / 127.)),
            );
        }
        let ticks = if self.range.span() == 0. {
            vec![(0.5, label(self.range.lo, 1.))]
        } else {
            let axis = Axis::new().range(self.range.lo..=self.range.hi);
            axis.locate(
                axis.mapping(self.range)?,
                ((r.h / (fs * 4.)) as usize).clamp(2, 5),
            )?
        };
        for (frac, value) in ticks {
            c.label(
                (x + 1.5 * fs, r.bottom() - r.h * frac + fs * 0.34),
                value,
                Anchor::Start,
                theme.muted,
                fs * 0.9,
            );
        }
        if !self.label.is_empty() {
            c.label((x, r.y - 8.), &self.label, Anchor::Start, theme.ink, fs);
        }
        Ok(())
    }
}

/// Independent x, y, and optional right y axes.
#[derive(Clone)]
pub struct Cartesian {
    pub layers: Vec<Layer>,
    pub x: Axis,
    pub y: Axis,
    pub right: Axis,
    pub legend: Legend,
    pub grid: Option<GridLines>,
    pub frame: Option<bool>,
    pub aspect: Option<f64>,
    pub colorbar: Option<Colorbar>,
    pub error: Option<Error>,
}
impl Default for Cartesian {
    fn default() -> Self {
        Self {
            layers: Vec::new(),
            x: Axis::new().padding(0.025),
            y: Axis::new().padding(0.06),
            right: Axis::new().padding(0.06),
            legend: Legend::Top,
            grid: None,
            frame: None,
            aspect: None,
            colorbar: None,
            error: None,
        }
    }
}
impl Cartesian {
    pub(crate) fn group(&self, mut i: usize) -> usize {
        while i > 0 && self.layers[i].style.link_previous {
            i -= 1;
        }
        i
    }
    pub fn push(&mut self, layer: Result<Layer>) {
        if self.error.is_some() {
            return;
        }
        match layer {
            Ok(layer) => self.layers.push(layer),
            Err(err) => self.error = Some(err),
        }
    }
    pub(crate) fn domains(&self) -> Result<(Domain, Domain, Domain)> {
        if let Some(e) = &self.error {
            return Err(e.clone());
        }
        let (mut x, mut y, mut right) = (Domain::empty(), Domain::empty(), Domain::empty());
        for layer in &self.layers {
            x.extend(layer.bounds.x);
            if layer.style.secondary {
                right.extend(layer.bounds.y);
            } else {
                y.extend(layer.bounds.y);
            }
        }
        if self.layers.is_empty() {
            return Err(Error::Empty);
        }
        if y.is_empty() && !right.is_empty() {
            y = right;
        }
        Ok((x, y, right))
    }
}
impl Draw for Cartesian {
    fn bounds(&self) -> Result<Shared> {
        let (x, y, _) = self.domains()?;
        Ok(Shared {
            x: Some(self.x.limits.unwrap_or((x.lo, x.hi))),
            y: Some(self.y.limits.unwrap_or((y.lo, y.hi))),
            ..Shared::default()
        })
    }
    fn measure(&self, outer: Rect, theme: &Theme, shared: Shared) -> Result<Shared> {
        let r = Layout::new(self, outer, theme, shared)?.rect;
        Ok(Shared {
            left: Some(r.x - outer.x),
            right: Some(outer.right() - r.right()),
            top: Some(r.y - outer.y),
            bottom: Some(outer.bottom() - r.bottom()),
            ..shared
        })
    }
    fn draw(&self, canvas: &mut Canvas, outer: Rect, theme: &Theme, shared: Shared) -> Result<()> {
        let layout = Layout::new(self, outer, theme, shared)?;
        let r = layout.rect;
        let x = layout.x.map;
        let y = layout.y.map;
        canvas.rect(r, Paint::fill(theme.panel));
        let grid = self.grid.unwrap_or(theme.grid_lines);
        let mut axis = Axes {
            canvas,
            rect: r,
            theme,
        };
        axis.horizontal(
            &self.x,
            &layout.x,
            matches!(grid, GridLines::Both | GridLines::X),
        );
        axis.vertical(
            &self.y,
            &layout.y,
            matches!(grid, GridLines::Both | GridLines::Y),
            false,
        );
        if let Some(right) = &layout.right {
            axis.vertical(&self.right, right, false, true);
        }
        let mut indices: Vec<_> = (0..self.layers.len()).collect();
        indices.sort_by_key(|&i| self.layers[i].style.z);
        let (x0, x1) = x.bounds();
        let (y0, y1) = y.bounds();
        canvas.group(
            Group::Viewport {
                rect: r,
                bounds: [x0, x1, y0, y1],
                x: x.scale,
                y: y.scale,
                shared_x: shared.x.is_some(),
                utc: matches!(self.x.format, Format::Date(_)) && self.x.ticks.is_none(),
                right: layout.right.as_ref().map(|t| {
                    let (lo, hi) = t.map.bounds();
                    (t.map.scale, lo, hi)
                }),
            },
            |canvas| {
                for i in indices {
                    let layer = &self.layers[i];
                    let id = self.group(i);
                    let style = layer.style.resolve(theme, id)?;
                    let y = if layer.style.secondary {
                        layout
                            .right
                            .as_ref()
                            .ok_or_else(|| Error::invalid("missing right axis"))?
                            .map
                    } else {
                        y
                    };
                    canvas.group(Group::Series(id), |canvas| {
                        layer.draw(&mut PlotArea {
                            canvas,
                            rect: r,
                            theme,
                            style,
                            x,
                            y,
                        })
                    })?;
                }
                Ok(())
            },
        )?;
        if self.frame.unwrap_or(theme.frame) {
            canvas.rect(r, Paint::stroke(theme.axis, 1.));
        }
        if let Some(bar) = &self.colorbar {
            let x = outer.right() - theme.font_size * 6.4;
            bar.draw(
                canvas,
                Rect::new(x, r.y + 10., theme.font_size, r.h - 16.),
                theme,
            )?;
        }
        layout.legend(canvas, self, theme)?;
        Ok(())
    }
}

struct Axes<'a> {
    canvas: &'a mut Canvas,
    rect: Rect,
    theme: &'a Theme,
}
impl Axes<'_> {
    fn horizontal(&mut self, axis: &Axis, data: &Ticks, grid: bool) {
        if !axis.visible {
            return;
        }
        let (r, t) = (self.rect, self.theme);
        let fs = t.font_size;
        for &(frac, ref text) in &data.ticks {
            let x = r.x + frac * r.w;
            if grid || axis.grid.is_some() {
                self.canvas.line(
                    (x, r.y),
                    (x, r.bottom()),
                    axis.grid.unwrap_or(Paint::stroke(t.grid, 1.)),
                );
            }
            if axis.tick_length != 0. {
                self.canvas.line(
                    (x, r.bottom()),
                    (x, r.bottom() - axis.tick_length),
                    Paint::stroke(axis.tick_color.unwrap_or(t.axis), 1.),
                );
            }
            if axis.show_labels && !text.is_empty() {
                let anchor = if axis.rotation == 0. {
                    Anchor::Middle
                } else if axis.rotation < 0. {
                    Anchor::End
                } else {
                    Anchor::Start
                };
                self.canvas.text(
                    Text::new(
                        (x, r.bottom() + fs * 1.6),
                        text,
                        axis.tick_color.unwrap_or(t.muted),
                        fs,
                    )
                    .anchor(anchor)
                    .rotate(axis.rotation),
                );
            }
        }
        self.minor(axis, data, true, false);
        if !axis.label.is_empty() {
            self.canvas.text(
                Text::new(
                    (r.center().0, r.bottom() + data.height + fs * 2.6),
                    &axis.label,
                    axis.label_color.unwrap_or(t.ink),
                    fs * 1.12,
                )
                .anchor(Anchor::Middle)
                .math(axis.math),
            );
        }
    }
    fn vertical(&mut self, axis: &Axis, data: &Ticks, grid: bool, right: bool) {
        if !axis.visible {
            return;
        }
        let (r, t) = (self.rect, self.theme);
        let fs = t.font_size;
        let (dir, edge, align) = if right {
            (1., r.right(), Anchor::Start)
        } else {
            (-1., r.x, Anchor::End)
        };
        for &(frac, ref text) in &data.ticks {
            let y = r.bottom() - frac * r.h;
            if grid || axis.grid.is_some() {
                let color = if data.map.value(frac).abs() < f64::EPSILON {
                    t.axis
                } else {
                    t.grid
                };
                self.canvas.line(
                    (r.x, y),
                    (r.right(), y),
                    axis.grid.unwrap_or(Paint::stroke(color, 1.)),
                );
            }
            if axis.tick_length != 0. {
                self.canvas.line(
                    (edge, y),
                    (edge - dir * axis.tick_length, y),
                    Paint::stroke(axis.tick_color.unwrap_or(t.axis), 1.),
                );
            }
            if axis.show_labels && !text.is_empty() {
                self.canvas.text(
                    Text::new(
                        (edge + dir * fs * 0.85, y + fs * 0.34),
                        text,
                        axis.tick_color.unwrap_or(t.muted),
                        fs,
                    )
                    .anchor(align)
                    .rotate(axis.rotation),
                );
            }
        }
        self.minor(axis, data, false, right);
        if !axis.label.is_empty() {
            let x = edge + dir * (data.width + fs * 2.12);
            self.canvas.text(
                Text::new(
                    (x, r.center().1),
                    &axis.label,
                    axis.label_color.unwrap_or(t.ink),
                    fs * 1.12,
                )
                .anchor(Anchor::Middle)
                .math(axis.math)
                .rotate(dir * 90.),
            );
        }
    }
    fn minor(&mut self, axis: &Axis, ticks: &Ticks, horizontal: bool, right: bool) {
        if axis.minor == 0 {
            return;
        }
        let r = self.rect;
        let paint = Paint::stroke(axis.tick_color.unwrap_or(self.theme.axis), 0.8);
        for pair in ticks.ticks.windows(2) {
            for i in 1..=axis.minor {
                let u = pair[0].0 + (pair[1].0 - pair[0].0) * i as f64 / (axis.minor + 1) as f64;
                if horizontal {
                    let x = r.x + u * r.w;
                    self.canvas
                        .line((x, r.bottom()), (x, r.bottom() + 3.), paint);
                } else {
                    let y = r.bottom() - u * r.h;
                    let x = if right { r.right() } else { r.x };
                    self.canvas
                        .line((x, y), (x + if right { 3. } else { -3. }, y), paint);
                }
            }
        }
    }
}
