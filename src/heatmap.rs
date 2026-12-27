use crate::Chart;
use kernix::TensorInput;
use rokivisual_core::*;
use rokivisual_plot::Colorbar;

/// A rectangular, possibly masked, scalar matrix. Row zero is at the top.
#[derive(Clone, Default)]
pub struct Heatmap {
    values: Vec<f64>,
    #[cfg(feature = "stats")]
    trees: Option<(crate::stats::Dendrogram, crate::stats::Dendrogram)>,
    cols: usize,
    cols_text: Vec<String>,
    rows_text: Vec<String>,
    palette: Option<Palette>,
    range: Option<Domain>,
    center: Option<f64>,
    format: Format,
    no_labels: bool,
    no_colorbar: bool,
    square: bool,
    gap: Option<f64>,
    error: Option<Error>,
}

/// Read a rank-two Kernix tensor or strided view in logical row order.
pub fn heatmap<T: Number>(matrix: &impl TensorInput<T>) -> Chart<Heatmap> {
    let mut body = Heatmap::default();
    match matrix.dims() {
        &[rows, cols] if rows > 0 && cols > 0 => {
            body.cols = cols;
            let cells = (0..rows).flat_map(|i| (0..cols).map(move |j| [i, j]));
            match cells
                .map(|ij| matrix.get(&ij).map(Number::to_f64).map_err(Error::Tensor))
                .collect()
            {
                Ok(v) => body.values = v,
                Err(e) => body.error = Some(e),
            }
        }
        [_, _] => body.error = Some(Error::Empty),
        dims => {
            body.error = Some(Error::Rank {
                expected: 2,
                actual: dims.len(),
            })
        }
    }
    Chart::new(body)
}

/// Heatmap from rows, without requiring the caller to construct a tensor.
pub fn heatmap_rows<K>(rows: impl IntoIterator<Item = impl Column<K>>) -> Chart<Heatmap> {
    let mut body = Heatmap::default();
    for row in rows {
        let v = match values(row) {
            Ok(v) => v,
            Err(e) => {
                body.error = Some(e);
                break;
            }
        };
        if body.values.is_empty() {
            body.cols = v.len();
        }
        if body.cols == 0 || body.cols != v.len() {
            body.error = Some(Error::invalid("expected nonempty rows of equal length"));
            break;
        }
        body.values.extend(v);
    }
    Chart::new(body)
}
impl Chart<Heatmap> {
    /// Override the continuous color scale for matrix values.
    pub fn colormap(mut self, p: Palette) -> Self {
        self.body.palette = Some(p);
        self
    }
    /// Use a fixed color domain and clamp values beyond its endpoints.
    pub fn value_range(mut self, min: f64, max: f64) -> Self {
        self.body.range = Some(Domain::new(min, max));
        self
    }
    /// Use a symmetric domain around a meaningful value, e.g. zero for returns.
    pub fn center(mut self, c: f64) -> Self {
        self.body.center = Some(c);
        self
    }
    /// Provide a label per column in original input order.
    pub fn x_labels(mut self, labels: impl IntoIterator<Item: ToString>) -> Self {
        self.body.cols_text = labels.into_iter().map(|x| x.to_string()).collect();
        self
    }
    /// Provide a label per row in original input order.
    pub fn y_labels(mut self, labels: impl IntoIterator<Item: ToString>) -> Self {
        self.body.rows_text = labels.into_iter().map(|x| x.to_string()).collect();
        self
    }
    /// Enable or suppress cell text. Text is skipped when it cannot fit.
    pub fn annotate(mut self, on: bool) -> Self {
        self.body.no_labels = !on;
        self
    }
    /// Format the displayed numeric values with a preset or callback.
    pub fn value_format(mut self, fmt: impl Into<Format>) -> Self {
        self.body.format = fmt.into();
        self
    }
    /// Toggle the vertical color scale.
    pub fn colorbar(mut self, on: bool) -> Self {
        self.body.no_colorbar = !on;
        self
    }
    /// Fit square cells within the available space.
    pub fn square(mut self, on: bool) -> Self {
        self.body.square = on;
        self
    }
    /// Set the gap between neighboring cells in logical pixels.
    pub fn cell_gap(mut self, px: f64) -> Self {
        self.body.gap = Some(px);
        self
    }
    /// Hide cells by logical row and column. Masked cells do not affect the scale.
    pub fn mask(mut self, mut hide: impl FnMut(usize, usize) -> bool) -> Self {
        for (i, v) in self.body.values.iter_mut().enumerate() {
            if hide(i / self.body.cols, i % self.body.cols) {
                *v = f64::NAN;
            }
        }
        self
    }
}
impl Draw for Heatmap {
    fn draw(&self, c: &mut Canvas, outer: Rect, t: &Theme, _: Shared) -> Result<()> {
        if let Some(e) = &self.error {
            return Err(e.clone());
        }
        if self.values.is_empty() || self.cols == 0 {
            return Err(Error::Empty);
        }
        let rows = self.values.len() / self.cols;
        let mut data = Domain::empty();
        for &v in &self.values {
            data.include(v);
        }
        if data.is_empty() {
            return Err(Error::Empty);
        }
        let mut domain = self.range.unwrap_or(data);
        if domain.is_empty() || !domain.span().is_finite() {
            return Err(Error::InvalidRange);
        }
        if let Some(center) = self.center {
            let rad = (center - domain.lo).abs().max((center - domain.hi).abs());
            domain = Domain::new(center - rad, center + rad);
            if !domain.span().is_finite() {
                return Err(Error::InvalidRange);
            }
        }
        let palette = self.palette.as_ref().unwrap_or(&t.colormap);
        palette.validate()?;
        let fs = t.font_size;
        if !self.rows_text.is_empty() {
            check_len(rows, self.rows_text.len(), "row labels")?;
        }
        if !self.cols_text.is_empty() {
            check_len(self.cols, self.cols_text.len(), "column labels")?;
        }
        let max_width = |labels: &[String], n: usize| {
            labels
                .iter()
                .map(|s| text_width(s, fs))
                .fold(text_width(&n.to_string(), fs), f64::max)
        };
        #[cfg(feature = "stats")]
        let clustered = self.trees.is_some();
        #[cfg(not(feature = "stats"))]
        let clustered = false;
        let tree_size = if clustered {
            (outer.w.min(outer.h) * 0.16).min(100.)
        } else {
            0.
        };
        let left = max_width(&self.rows_text, rows) + fs * 2.35 + tree_size;
        let right = if self.no_colorbar { fs * 1.6 } else { fs * 7.9 };
        let mut r = Rect::new(
            outer.x + left,
            outer.y + fs * 1.5 + tree_size,
            outer.w - left - right,
            outer.h - fs * 5. - tree_size,
        );
        r.require(35., 35.)?;
        if self.square {
            let side = (r.w / self.cols as f64).min(r.h / rows as f64);
            r = r.inset(
                (r.w - side * self.cols as f64) / 2.,
                (r.h - side * rows as f64) / 2.,
            );
        }
        let (dw, dh) = (r.w / self.cols as f64, r.h / rows as f64);
        let gap = self.gap.unwrap_or(if dw.min(dh) > 9. { 1.5 } else { 0. });
        if !gap.is_finite() || gap < 0. || gap >= dw.min(dh) {
            return Err(Error::invalid("invalid heatmap gap"));
        }
        #[cfg(feature = "stats")]
        let order = self.trees.as_ref().map(|(row, col)| {
            row.draw(
                c,
                Rect::new(r.x - left + fs, r.y, tree_size - fs, r.h),
                false,
                t.muted,
            );
            col.draw(
                c,
                Rect::new(r.x, r.y - tree_size, r.w, tree_size - fs * 0.4),
                true,
                t.muted,
            );
            (row.order(), col.order())
        });
        #[cfg(not(feature = "stats"))]
        let order: Option<(&[usize], &[usize])> = None;
        let row_id = |i: usize| order.map_or(i, |(rows, _)| rows[i]);
        let col_id = |i: usize| order.map_or(i, |(_, cols)| cols[i]);
        for i in 0..self.values.len() {
            let (row, col) = (i / self.cols, i % self.cols);
            let (original_row, original_col) = (row_id(row), col_id(col));
            let v = self.values[original_row * self.cols + original_col];
            let x = r.x + col as f64 * dw;
            let y = r.y + row as f64 * dh;
            let frac = if domain.span() == 0. {
                0.5
            } else {
                (v - domain.lo) / domain.span()
            };
            let fill = if v.is_finite() {
                palette.sample(frac)
            } else {
                t.missing
            };
            let g = if gap == 0. { -0.2 } else { gap };
            c.rect(Rect::new(x, y, dw - g, dh - g), Paint::fill(fill));
            if v.is_finite() {
                c.tooltip(format!("[{original_row}, {original_col}] {v}"));
                if !self.no_labels && dh > fs * 1.5 {
                    let s = self.format.format(v, domain.span().max(0.001) / 100.)?;
                    if text_width(&s, fs) + 8. < dw {
                        c.label(
                            (x + dw / 2., y + dh / 2. + fs * 0.34),
                            s,
                            Anchor::Middle,
                            fill.contrast(),
                            fs,
                        );
                    }
                }
            }
        }
        let step = ((max_width(&self.cols_text, self.cols) + fs) / dw)
            .ceil()
            .max(1.) as usize;
        for i in (0..self.cols).step_by(step) {
            let label = self
                .cols_text
                .get(col_id(i))
                .cloned()
                .unwrap_or_else(|| col_id(i).to_string());
            c.label(
                (r.x + (i as f64 + 0.5) * dw, r.bottom() + fs * 1.65),
                label,
                Anchor::Middle,
                t.muted,
                fs,
            );
        }
        for i in (0..rows).step_by((fs * 1.6 / dh).ceil().max(1.) as usize) {
            let label = self
                .rows_text
                .get(row_id(i))
                .cloned()
                .unwrap_or_else(|| row_id(i).to_string());
            c.label(
                (r.x - fs * 0.85, r.y + (i as f64 + 0.5) * dh + fs * 0.34),
                label,
                Anchor::End,
                t.muted,
                fs,
            );
        }
        if !self.no_colorbar {
            Colorbar::new(palette.clone(), domain.lo, domain.hi).draw(
                c,
                Rect::new(r.right() + fs * 1.5, r.y + 4., fs, r.h - 8.),
                t,
            )?;
        }
        Ok(())
    }
}

#[cfg(feature = "stats")]
pub(crate) fn error(e: Error) -> Chart<Heatmap> {
    Chart::new(Heatmap {
        error: Some(e),
        ..Default::default()
    })
}

/// Use Euclidean distances and average linkage to reorder both tensor axes.
#[cfg(feature = "stats")]
pub fn clustermap<N: Number>(t: &impl TensorInput<N>) -> Chart<Heatmap> {
    heatmap(t).cluster(crate::Distance::Euclidean, crate::Linkage::Average)
}
#[cfg(feature = "stats")]
impl Chart<Heatmap> {
    /// Reorder both axes by hierarchical clustering, preserving original labels.
    pub fn cluster(mut self, metric: crate::Distance, linkage: crate::Linkage) -> Self {
        if self.body.error.is_some() || self.body.values.is_empty() {
            return self;
        }
        let rows: Vec<_> = self
            .body
            .values
            .chunks_exact(self.body.cols)
            .map(<[f64]>::to_vec)
            .collect();
        let cols: Vec<Vec<_>> = (0..self.body.cols)
            .map(|j| rows.iter().map(|r| r[j]).collect())
            .collect();
        let fit = |v: &[Vec<f64>]| crate::stats::Dendrogram::fit(v, metric, linkage);
        match fit(&rows).and_then(|a| Ok((a, fit(&cols)?))) {
            Ok(v) => self.body.trees = Some(v),
            Err(e) => self.body.error = Some(e),
        }
        self
    }
}
