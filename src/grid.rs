use crate::Chart;
use rokivisual_core::*;
use std::sync::Arc;

/// Heterogeneous row-major panels. Grids can be nested for irregular layouts.
#[derive(Clone, Default)]
pub struct Grid {
    columns: usize,
    panels: Vec<Arc<dyn Draw>>,
    gap: f64,
    widths: Vec<f64>,
    heights: Vec<f64>,
    align: bool,
    share_x: bool,
    share_y: bool,
    pub(crate) error: Option<Error>,
}
/// Create a row-major figure with a fixed number of columns.
pub fn grid(columns: usize) -> Chart<Grid> {
    Chart::new(Grid {
        columns,
        ..Grid::default()
    })
    .size(1100, 640)
}
impl Chart<Grid> {
    /// Append any chart or nested grid. The enclosing grid chooses the panel size.
    pub fn panel<T: Draw + 'static>(mut self, chart: Chart<T>) -> Self {
        self.body.panels.push(Arc::new(chart));
        self
    }
    /// Set both horizontal and vertical gaps in logical pixels.
    pub fn gap(mut self, px: f64) -> Self {
        self.body.gap = px;
        self
    }
    /// Set one positive relative width per column.
    pub fn widths(mut self, weights: impl IntoIterator<Item = f64>) -> Self {
        self.body.widths = weights.into_iter().collect();
        self
    }
    /// Set one positive relative height per row.
    pub fn heights(mut self, weights: impl IntoIterator<Item = f64>) -> Self {
        self.body.heights = weights.into_iter().collect();
        self
    }
    /// Align neighboring viewports without forcing unrelated axes to share limits.
    pub fn align(mut self) -> Self {
        self.body.align = true;
        self
    }
    /// Use a common data extent and align the left and right plot margins.
    pub fn share_x(mut self) -> Self {
        self.body.share_x = true;
        self
    }
    /// Use a common data extent and align the top and bottom plot margins.
    pub fn share_y(mut self) -> Self {
        self.body.share_y = true;
        self
    }
    /// Append a fallible chart and defer its construction error to output.
    pub fn try_panel<T: Draw + 'static>(self, chart: Result<Chart<T>>) -> Self {
        match chart {
            Ok(chart) => self.panel(chart),
            Err(e) => self.fail(e),
        }
    }
    pub(crate) fn fail(mut self, e: Error) -> Self {
        self.body.error = Some(e);
        self
    }
}

fn span(length: f64, gap: f64, n: usize, weights: &[f64]) -> Result<Vec<(f64, f64)>> {
    let available = length - gap * (n - 1) as f64;
    if !gap.is_finite() || gap < 0. || available < n as f64 {
        return Err(Error::TooSmall);
    }
    if !weights.is_empty() {
        check_len(n, weights.len(), "panel weights")?;
    }
    let total = if weights.is_empty() {
        n as f64
    } else {
        weights.iter().sum::<f64>()
    };
    if !total.is_finite() || weights.iter().any(|&v| v <= 0.) {
        return Err(Error::invalid("panel weights must be positive and finite"));
    }
    let mut origin = 0.;
    Ok((0..n)
        .map(|i| {
            let len = available * (weights.get(i).copied().unwrap_or(1.) / total);
            let offset = origin;
            origin += len + gap;
            (offset, len)
        })
        .collect())
}
impl Draw for Grid {
    fn draw(&self, c: &mut Canvas, r: Rect, theme: &Theme, _: Shared) -> Result<()> {
        if let Some(e) = &self.error {
            return Err(e.clone());
        }
        if self.columns == 0 {
            return Err(Error::ZeroColumns);
        }
        if self.panels.is_empty() {
            return Err(Error::Empty);
        }
        let rows = self.panels.len().div_ceil(self.columns);
        if r.w / (self.columns as f64) < 144. || r.h / (rows as f64) < 105. {
            return Err(Error::TooSmall);
        }
        let xs = span(r.w, self.gap, self.columns, &self.widths)?;
        let ys = span(r.h, self.gap, rows, &self.heights)?;
        let cell = |i: usize| {
            let (x, w) = xs[i % self.columns];
            let (y, h) = ys[i / self.columns];
            Rect::new(r.x + x, r.y + y, w, h)
        };
        let mut common = Shared::default();
        if self.share_x || self.share_y {
            let (mut x, mut y) = (Domain::empty(), Domain::empty());
            for panel in &self.panels {
                let b = panel.bounds()?;
                if let Some(dx) = b.x {
                    x.extend(dx.into());
                }
                if let Some(dy) = b.y {
                    y.extend(dy.into());
                }
            }
            if self.share_x && !x.is_empty() {
                common.x = Some((x.lo, x.hi));
            }
            if self.share_y && !y.is_empty() {
                common.y = Some((y.lo, y.hi));
            }
        }
        let mut col_margins = vec![Shared::default(); self.columns];
        let mut row_margins = vec![Shared::default(); rows];
        if self.share_x || self.share_y || self.align {
            let extend = |v: &mut Option<f64>, margin: Option<f64>| {
                if let Some(px) = margin {
                    *v = Some(v.unwrap_or(0.).max(px));
                }
            };
            for (i, panel) in self.panels.iter().enumerate() {
                let margins = panel.measure(cell(i), theme, common)?;
                if self.share_x || self.align {
                    let col = &mut col_margins[i % self.columns];
                    extend(&mut col.left, margins.left);
                    extend(&mut col.right, margins.right);
                }
                if self.share_y || self.align {
                    let row = &mut row_margins[i / self.columns];
                    extend(&mut row.top, margins.top);
                    extend(&mut row.bottom, margins.bottom);
                }
            }
        }
        for (i, panel) in self.panels.iter().enumerate() {
            let rect = cell(i);
            let col = col_margins[i % self.columns];
            let row = row_margins[i / self.columns];
            let hints = Shared {
                left: col.left,
                right: col.right,
                top: row.top,
                bottom: row.bottom,
                ..common
            };
            c.group(Group::Clip(rect), |c| panel.draw(c, rect, theme, hints))?;
        }
        Ok(())
    }
}

/// A centered text panel for annotations or summary metrics in a grid.
#[derive(Clone)]
pub struct Note(String);
/// Create a text-only panel. Newline characters separate centered lines.
pub fn note(s: impl Into<String>) -> Chart<Note> {
    Chart::new(Note(s.into()))
}
impl Draw for Note {
    fn draw(&self, c: &mut Canvas, r: Rect, t: &Theme, _: Shared) -> Result<()> {
        let n = self.0.lines().count();
        let size = self
            .0
            .lines()
            .map(|line| (r.w - 24.) / text_width(line, 1.).max(1.))
            .fold(t.title_size.min(r.h / (n.max(1) as f64 * 1.5)), f64::min);
        for (i, line) in self.0.lines().enumerate() {
            let (x, y) = r.center();
            c.text(
                Text::new(
                    (
                        x,
                        y + (i as f64 - (n - 1) as f64 / 2.) * size * 1.45 + size * 0.34,
                    ),
                    line,
                    t.ink,
                    size,
                )
                .anchor(Anchor::Middle)
                .bold(),
            );
        }
        Ok(())
    }
}
