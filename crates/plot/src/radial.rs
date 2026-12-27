use crate::Style;
use rokivisual_core::*;
use std::f64::consts::{FRAC_PI_2, TAU};

fn radial(origin: Point, r: f64, angle: f64) -> Point {
    (origin.0 + r * angle.cos(), origin.1 - r * angle.sin())
}
fn sector(center: Point, outer: f64, inner: f64, a: f64, b: f64) -> Vec<Point> {
    let n = (((a - b).abs() * outer / 2.).ceil() as usize).clamp(2, 2048);
    let at = |i: usize, r| radial(center, r, a + (b - a) * i as f64 / n as f64);
    let mut pts: Vec<_> = (0..=n).map(|i| at(i, outer)).collect();
    if inner > 0. {
        pts.extend((0..=n).rev().map(|i| at(i, inner)));
    } else {
        pts.push(center);
    }
    pts
}

#[derive(Clone)]
pub struct Pie {
    pub data: Result<Vec<(String, f64)>>,
    pub hole: f64,
    pub angle: f64,
    pub center: String,
    pub show_values: bool,
    pub show_legend: bool,
    pub explode: Vec<f64>,
    pub precision: usize,
}
impl Pie {
    pub fn new(data: Result<Vec<(String, f64)>>) -> Self {
        Self {
            data,
            hole: 0.,
            angle: 90.,
            center: String::new(),
            show_values: true,
            show_legend: true,
            explode: Vec::new(),
            precision: 1,
        }
    }
}
impl Draw for Pie {
    fn draw(&self, c: &mut Canvas, r: Rect, t: &Theme, _: Shared) -> Result<()> {
        let v = self.data.as_ref().map_err(Clone::clone)?;
        if v.is_empty() {
            return Err(Error::Empty);
        }
        let total: f64 = v.iter().map(|p| p.1).sum();
        if v.iter().any(|p| p.1 < 0. || !p.1.is_finite()) || total <= 0. || !total.is_finite() {
            return Err(Error::invalid(
                "pie values must be finite, nonnegative and total more than zero",
            ));
        }
        if !(0.0..1.0).contains(&self.hole) || !self.angle.is_finite() || self.precision > 10 {
            return Err(Error::invalid("invalid pie radius, angle or precision"));
        }
        if !self.explode.is_empty() {
            check_len(v.len(), self.explode.len(), "sector offsets")?;
        }
        if self.explode.iter().any(|x| !(0.0..=1.0).contains(x)) {
            return Err(Error::invalid("sector offsets must be in [0,1]"));
        }
        let fs = t.font_size;
        let row = fs * 2.;
        let legend_w = if self.show_legend {
            if v.len() as f64 * row > r.h {
                return Err(Error::TooSmall);
            }
            v.iter().map(|(s, _)| text_width(s, fs)).fold(0., f64::max) + fs * 4.
        } else {
            0.
        };
        let radius = ((r.w - legend_w).min(r.h) / 2. - fs * 1.6)
            / (1. + self.explode.iter().copied().fold(0., f64::max));
        if radius < 24. {
            return Err(Error::TooSmall);
        }
        let center = (r.center().0 - legend_w / 2., r.center().1);
        let mut a = self.angle.to_radians();
        for (i, (name, value)) in v.iter().enumerate() {
            let color = t.palette.at(i);
            let f = value / total;
            let b = a - TAU * f;
            let mid = (a + b) * 0.5;
            let p = radial(
                center,
                radius * self.explode.get(i).copied().unwrap_or(0.),
                mid,
            );
            c.group(Group::Series(i), |c| {
                if f == 0. {
                    return Ok(());
                }
                c.polygon(
                    sector(p, radius, radius * self.hole, a, b),
                    Paint::fill(color).edge(t.background, 1.8),
                );
                let s = Format::Percent(self.precision).format(f, 1.)?;
                c.tooltip(format!("{name} · {value} ({s})"));
                let at = radius * (0.5 + 0.5 * self.hole).max(0.61);
                if self.show_values
                    && (a - b) * at > text_width(&s, fs) + 8.
                    && radius * (1. - self.hole) > fs * 1.7
                {
                    let (x, y) = radial(p, at, mid);
                    c.text(
                        Text::new((x, y + fs * 0.35), s, color.contrast(), fs)
                            .anchor(Anchor::Middle)
                            .bold(),
                    );
                }
                Ok(())
            })?;
            if self.show_legend {
                let x = r.right() - legend_w + fs * 0.4;
                let y = r.center().1 + (i as f64 - (v.len() - 1) as f64 / 2.) * row;
                c.group(Group::Legend(i), |c| {
                    c.circle((x, y), fs * 0.4, Paint::fill(color));
                    c.label((x + fs, y + fs * 0.33), name, Anchor::Start, t.ink, fs);
                    Ok(())
                })?;
            }
            a = b;
        }
        if !self.center.is_empty() {
            let size = t
                .title_size
                .min(radius * self.hole * 1.7 / text_width(&self.center, 1.).max(1.));
            if size <= 0. {
                return Err(Error::invalid("center text needs a donut hole"));
            }
            c.text(
                Text::new(
                    (center.0, center.1 + size * 0.35),
                    &self.center,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RadialMark {
    Line,
    Dots,
    Bar(f64),
    Radar,
}
#[derive(Clone)]
pub struct RadialSeries {
    pub points: Vec<Point>,
    pub style: Style,
    pub mark: RadialMark,
}
#[derive(Clone)]
pub struct Polar {
    pub series: Vec<RadialSeries>,
    pub spokes: Vec<String>,
    pub rings: usize,
    pub angle: f64,
    pub clockwise: bool,
    pub max: Option<f64>,
    pub error: Option<Error>,
}
impl Default for Polar {
    fn default() -> Self {
        Self {
            series: Vec::new(),
            spokes: Vec::new(),
            rings: 4,
            angle: 0.,
            clockwise: false,
            max: None,
            error: None,
        }
    }
}
impl Polar {
    pub fn push(&mut self, mark: RadialMark, points: Result<Vec<Point>>) {
        match points {
            Ok(points) => self.series.push(RadialSeries {
                points,
                mark,
                style: Style::default(),
            }),
            Err(err) => self.error = Some(err),
        }
    }
}
impl Draw for Polar {
    fn draw(&self, c: &mut Canvas, r: Rect, t: &Theme, _: Shared) -> Result<()> {
        if let Some(e) = &self.error {
            return Err(e.clone());
        }
        let mut max = 0.0f64;
        for series in &self.series {
            if series.points.is_empty() {
                return Err(Error::Empty);
            }
            if let RadialMark::Bar(w) = series.mark
                && !(w > 0. && w <= TAU)
            {
                return Err(Error::invalid("radial bar width must be in (0, 2π]"));
            }
            if series.mark == RadialMark::Radar {
                check_len(self.spokes.len(), series.points.len(), "radar samples")?;
            }
            for &(theta, value) in &series.points {
                if !theta.is_finite() || !value.is_finite() || value < 0. {
                    return Err(Error::invalid(
                        "expected finite angles and nonnegative radii",
                    ));
                }
                max = max.max(value);
            }
        }
        if let Some(m) = self.max {
            max = m;
        }
        if !max.is_finite() || max <= 0. || !(1..=100).contains(&self.rings) {
            return Err(Error::InvalidRange);
        }
        let fs = t.font_size;
        let count = if self.spokes.is_empty() {
            8
        } else {
            self.spokes.len()
        };
        if count < 3 {
            return Err(Error::invalid("radar requires at least three axes"));
        }
        let has_legend = self.series.iter().any(|s| !s.style.label.is_empty());
        let header = if has_legend { 2. * fs } else { 0. };
        let margin = self
            .spokes
            .iter()
            .map(|s| text_width(s, fs))
            .fold(fs * 3., f64::max);
        let radius = (r.w / 2. - margin - fs * 1.6).min((r.h - header) / 2. - fs * 2.7);
        if radius < 30. {
            return Err(Error::TooSmall);
        }
        let mid = (r.center().0, r.center().1 + header * 0.5);
        let theta = |a: f64| self.angle.to_radians() + if self.clockwise { -a } else { a };
        let angle = |i: usize| theta(i as f64 * TAU / count as f64);
        let grid = Paint::stroke(t.grid, 1.);
        for i in 1..=self.rings {
            let frac = i as f64 / self.rings as f64;
            let rad = frac * radius;
            if self.spokes.is_empty() {
                c.circle(mid, rad, grid);
            } else {
                c.polygon(
                    (0..count).map(|j| radial(mid, rad, angle(j))).collect(),
                    grid,
                );
            }
            let (x, y) = radial(mid, rad, FRAC_PI_2 - 0.18);
            c.label(
                (x, y + fs * 0.35),
                label(frac * max, max / self.rings as f64),
                Anchor::Start,
                t.muted,
                fs * 0.85,
            );
        }
        for j in 0..count {
            let a = angle(j);
            c.line(mid, radial(mid, radius, a), grid);
            let (x, y) = radial(mid, radius + fs * 1.35, a);
            let align = if a.cos().abs() < 0.1 {
                Anchor::Middle
            } else if a.cos() > 0. {
                Anchor::Start
            } else {
                Anchor::End
            };
            let text = self
                .spokes
                .get(j)
                .cloned()
                .unwrap_or_else(|| format!("{}°", j * 360 / count));
            c.label((x, y + fs * 0.35), text, align, t.ink, fs);
        }
        let mut lx = r.x + fs * 2.;
        for (i, s) in self.series.iter().enumerate() {
            let sty = s.style.resolve(t, i)?;
            let pos = |&(a, v): &Point| radial(mid, radius * (v / max).min(1.), theta(a));
            c.group(Group::Series(i), |c| {
                match s.mark {
                    RadialMark::Line => {
                        c.polyline(s.points.iter().map(pos).collect(), sty.stroke())
                    }
                    RadialMark::Dots => (),
                    RadialMark::Radar => {
                        let pts: Vec<_> = s.points.iter().map(pos).collect();
                        c.polygon(
                            pts.clone(),
                            Paint::fill(sty.fill).opacity(0.18 * sty.opacity),
                        );
                        c.polygon(pts, sty.stroke());
                    }
                    RadialMark::Bar(w) => {
                        for &(a, v) in &s.points {
                            c.polygon(
                                sector(
                                    mid,
                                    radius * (v / max).min(1.),
                                    0.,
                                    theta(a - w / 2.),
                                    theta(a + w / 2.),
                                ),
                                sty.patch(),
                            );
                            c.tooltip(label(v, 1.));
                        }
                    }
                }
                if sty.marker.is_some() || matches!(s.mark, RadialMark::Dots | RadialMark::Radar) {
                    for p in &s.points {
                        c.symbol(
                            pos(p),
                            sty.marker.unwrap_or(Marker::Circle),
                            sty.marker_size,
                            sty.patch(),
                        );
                        c.tooltip(label(p.1, 1.));
                    }
                }
                Ok(())
            })?;
            if !s.style.label.is_empty() {
                c.group(Group::Legend(i), |c| {
                    c.circle((lx, r.y + fs), fs * 0.36, sty.patch());
                    c.label(
                        (lx + fs * 0.8, r.y + fs * 1.34),
                        &s.style.label,
                        Anchor::Start,
                        t.ink,
                        fs,
                    );
                    Ok(())
                })?;
                lx += text_width(&s.style.label, fs) + fs * 2.8;
            }
        }
        Ok(())
    }
}
