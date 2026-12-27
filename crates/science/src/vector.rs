use crate::{Field, linspace};
use rokivisual_core::*;
use rokivisual_plot::{Bounds, Layer};
use std::ops::RangeInclusive;

/// (x, y, dx, dy) vectors in physical coordinates.
pub type Vector = (f64, f64, f64, f64);
pub fn quiver(vectors: Vec<Vector>, scale: f64) -> Result<Layer> {
    if !scale.is_finite() {
        return Err(Error::InvalidRange);
    }
    let mut bounds = Bounds::empty();
    let mut lines = Vec::new();
    for (x, y, u, v) in vectors {
        if [x, y, u, v].iter().any(|a| !a.is_finite()) {
            continue;
        }
        let end = (x + scale * u, y + scale * v);
        bounds.include((x, y));
        bounds.include(end);
        lines.push(((x, y), end));
    }
    if lines.is_empty() {
        return Err(Error::Empty);
    }
    Ok(Layer::new(bounds, move |area| {
        for &(from, to) in &lines {
            let paint = area.style.stroke();
            let start = area.project(from);
            let end = area.project(to);
            if start == end {
                area.canvas
                    .circle(start, area.style.width, area.style.patch());
            } else {
                area.canvas
                    .arrow(start, end, paint, area.style.marker_size * 1.35);
            }
        }
        Ok(())
    }))
}

#[derive(Clone, Debug)]
pub struct VectorField {
    u: Field,
    v: Field,
}
impl VectorField {
    pub fn new(u: Field, v: Field) -> Result<Self> {
        if u.x != v.x || u.y != v.y {
            return Err(Error::invalid("vector component grids must match"));
        }
        Ok(Self { u, v })
    }
    pub fn sample(
        x: RangeInclusive<f64>,
        y: RangeInclusive<f64>,
        shape: (usize, usize),
        mut f: impl FnMut(f64, f64) -> Point,
    ) -> Result<Self> {
        let (x, y) = (linspace(x, shape.0)?, linspace(y, shape.1)?);
        let mut u = Vec::new();
        let mut v = Vec::new();
        for &b in &y {
            for &a in &x {
                let p = f(a, b);
                u.push(p.0);
                v.push(p.1);
            }
        }
        Self::new(Field::new(&x, &y, u)?, Field::new(x, y, v)?)
    }
    pub fn vectors(&self) -> impl Iterator<Item = Vector> + '_ {
        let nx = self.u.x.len();
        self.u
            .z
            .iter()
            .zip(&self.v.z)
            .enumerate()
            .map(move |(i, (&u, &v))| (self.u.x[i % nx], self.u.y[i / nx], u, v))
    }
    pub fn bounds(&self) -> Bounds {
        let x = &self.u.x;
        let y = &self.u.y;
        Bounds::new((x[0], x[x.len() - 1]), (y[0], y[y.len() - 1]))
    }
    pub fn magnitude(&self) -> Field {
        let mut field = self.u.clone();
        for (u, &v) in field.z.iter_mut().zip(&self.v.z) {
            *u = u.hypot(v);
        }
        field
    }
    fn direction(&self, p: Point) -> Option<Point> {
        let u = self.u.interpolate(p.0, p.1)?;
        let v = self.v.interpolate(p.0, p.1)?;
        let m = u.hypot(v);
        (m > 0. && m.is_finite()).then_some((u / m, v / m))
    }
    fn advance(&self, p: Point, h: f64) -> Option<Point> {
        let move_by = |(x, y): Point, d: f64| (p.0 + x * d, p.1 + y * d);
        let k1 = self.direction(p)?;
        let k2 = self.direction(move_by(k1, h / 2.))?;
        let k3 = self.direction(move_by(k2, h / 2.))?;
        let k4 = self.direction(move_by(k3, h))?;
        let dx = k1.0 + 2. * (k2.0 + k3.0) + k4.0;
        let dy = k1.1 + 2. * (k2.1 + k3.1) + k4.1;
        Some(move_by((dx, dy), h / 6.))
    }
    /// Trace one streamline by fourth-order Runge–Kutta on the normalized
    /// direction field. Ends at a boundary, a zero, a loop or the step limit.
    pub fn trace(&self, seed: Point, step: f64, max_steps: usize) -> Result<Vec<Point>> {
        if step == 0. || !step.is_finite() || max_steps == 0 {
            return Err(Error::InvalidRange);
        }
        let mut path = vec![seed];
        let mut p = seed;
        for i in 0..max_steps {
            let Some(next) = self.advance(p, step) else {
                break;
            };
            if self.direction(next).is_none() || next == p {
                break;
            }
            path.push(next);
            p = next;
            if i >= 6 && (p.0 - seed.0).hypot(p.1 - seed.1) < step.abs() * 0.8 {
                break;
            }
        }
        Ok(path)
    }
    pub fn streamlines(&self, density: usize) -> Result<Layer> {
        if !(2..=128).contains(&density) {
            return Err(Error::invalid("streamline density must be 2..=128"));
        }
        let bounds = self.bounds();
        let h = bounds.x.span().min(bounds.y.span()) / (density * 5) as f64;
        let index = |(x, y): Point| {
            let coord =
                |v, d: Domain| (((v - d.lo) / d.span() * density as f64) as usize).min(density - 1);
            coord(x, bounds.x) + density * coord(y, bounds.y)
        };
        let mut occupied = vec![false; density * density];
        let mut paths = Vec::new();
        for j in 0..density {
            for i in 0..density {
                let seed = (
                    bounds.x.lo + bounds.x.span() * (i as f64 + 0.5) / density as f64,
                    bounds.y.lo + bounds.y.span() * (j as f64 + 0.5) / density as f64,
                );
                if occupied[index(seed)] {
                    continue;
                }
                let mut path = Vec::new();
                for step in [-h, h] {
                    let trace = self.trace(seed, step, density * 20)?;
                    let mut part: Vec<_> = trace
                        .into_iter()
                        .skip(1)
                        .take_while(|&p| !occupied[index(p)])
                        .collect();
                    if step < 0. {
                        part.reverse();
                        part.push(seed);
                    }
                    for &p in &part {
                        if index(p) != index(seed) {
                            occupied[index(p)] = true;
                        }
                    }
                    path.extend(part);
                }
                occupied[index(seed)] = true;
                if path.len() >= 4 {
                    paths.push(path);
                }
            }
        }
        if paths.is_empty() {
            return Err(Error::Empty);
        }
        Ok(Layer::new(bounds, move |area| {
            for path in &paths {
                area.polyline(path.iter().copied(), area.style.stroke());
                let i = path.len() / 2;
                area.canvas.arrow(
                    area.project(path[i - 2]),
                    area.project(path[i + 1]),
                    area.style.stroke(),
                    area.style.marker_size,
                );
            }
            Ok(())
        }))
    }
}

/// Wind barbs with a fixed screen length. (u,v) points in the direction
/// of flow. The shaft points toward the source. Half, full and pennant
/// symbols represent 5, 10 and 50 speed units respectively.
pub fn barbs(vectors: Vec<Vector>, length: f64) -> Result<Layer> {
    if !length.is_finite() || length <= 0. {
        return Err(Error::invalid("barb length must be positive"));
    }
    let mut bounds = Bounds::empty();
    for &(x, y, u, v) in &vectors {
        if !u.is_finite() || !v.is_finite() || u.hypot(v) > 1000. {
            return Err(Error::invalid(
                "barb speeds must be finite and at most 1000, rescale units if needed",
            ));
        }
        bounds.include((x, y));
    }
    if bounds.x.is_empty() {
        return Err(Error::Empty);
    }
    Ok(Layer::new(bounds, move |area| {
        let s = area.style;
        for &(x, y, u, v) in &vectors {
            let p = area.project((x, y));
            if !area.rect.contains(p) {
                continue;
            }
            let speed = u.hypot(v);
            let fives = (speed / 5.).round() as usize;
            if fives == 0 {
                area.canvas.circle(p, 0.11 * length, s.stroke());
                continue;
            }
            let (dx, dy) = (-u / speed, v / speed);
            let at = |along: f64, across: f64| {
                (
                    p.0 + length * (dx * along - dy * across),
                    p.1 + length * (dy * along + dx * across),
                )
            };
            area.canvas.line(p, at(1., 0.), s.stroke());
            area.canvas.tooltip(label(speed, 1.));
            let (flags, full, half) = (fives / 10, (fives % 10) / 2, fives % 2);
            let gap = 0.13_f64.min(0.9 / (2 * flags + full + half) as f64);
            let mut cursor = 1.;
            for _ in 0..flags {
                area.canvas.polygon(
                    vec![at(cursor, 0.), at(cursor, 0.37), at(cursor - 1.6 * gap, 0.)],
                    s.patch(),
                );
                cursor -= 2. * gap;
            }
            for _ in 0..full {
                area.canvas
                    .line(at(cursor, 0.), at(cursor + 0.12, 0.35), s.stroke());
                cursor -= gap;
            }
            if half == 1 {
                if fives == 1 {
                    cursor -= gap;
                }
                area.canvas
                    .line(at(cursor, 0.), at(cursor + 0.06, 0.175), s.stroke());
            }
        }
        Ok(())
    }))
}
