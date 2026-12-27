use kernix::TensorInput;
use rokivisual_core::*;
use rokivisual_plot::{Bounds, Key, Layer};
use std::ops::RangeInclusive;

pub type Point3 = (f64, f64, f64);

fn coordinates(v: &[f64]) -> Result<()> {
    if v.len() < 2
        || !v.iter().all(|x| x.is_finite())
        || !v
            .windows(2)
            .all(|p| p[1] > p[0] && (p[1] - p[0]).is_finite())
    {
        return Err(Error::invalid(
            "grid axes need at least two strictly increasing finite values",
        ));
    }
    Ok(())
}
pub fn linspace(interval: RangeInclusive<f64>, n: usize) -> Result<Vec<f64>> {
    let (a, b) = interval.into_inner();
    if n < 2 || a >= b || !(b - a).is_finite() {
        return Err(Error::InvalidRange);
    }
    let mut v = Vec::new();
    v.try_reserve_exact(n)
        .map_err(|_| Error::invalid("grid is too large"))?;
    v.extend((0..n - 1).map(|i| a + (b - a) * (i as f64 / (n - 1) as f64)));
    v.push(b);
    coordinates(&v)?;
    Ok(v)
}

/// Scalar field sampled at a rectilinear grid. The last index varies fastest.
/// NaNs and infinities mask samples and adjacent triangles.
#[derive(Clone, Debug)]
pub struct Field {
    pub(crate) x: Vec<f64>,
    pub(crate) y: Vec<f64>,
    pub(crate) z: Vec<f64>,
}

impl Field {
    pub fn new<X, Y, Z>(x: impl Column<X>, y: impl Column<Y>, z: impl Column<Z>) -> Result<Self> {
        let (x, y, z) = (values(x)?, values(y)?, values(z)?);
        coordinates(&x)?;
        coordinates(&y)?;
        check_len(
            x.len().checked_mul(y.len()).ok_or(Error::InvalidRange)?,
            z.len(),
            "grid samples",
        )?;
        Ok(Self { x, y, z })
    }
    pub fn sample(
        x: RangeInclusive<f64>,
        y: RangeInclusive<f64>,
        shape: (usize, usize),
        mut f: impl FnMut(f64, f64) -> f64,
    ) -> Result<Self> {
        let xs = linspace(x, shape.0)?;
        let ys = linspace(y, shape.1)?;
        let mut z = Vec::new();
        z.try_reserve_exact(xs.len().checked_mul(ys.len()).ok_or(Error::InvalidRange)?)
            .map_err(|_| Error::invalid("grid is too large"))?;
        for &y in &ys {
            for &x in &xs {
                z.push(f(x, y));
            }
        }
        Ok(Self { x: xs, y: ys, z })
    }
    pub fn from_tensor<N: Number>(t: &impl TensorInput<N>) -> Result<Self> {
        let &[rows, cols] = t.dims() else {
            return Err(Error::Rank {
                expected: 2,
                actual: t.dims().len(),
            });
        };
        if cols < 2 || rows < 2 {
            return Err(Error::invalid("a field needs at least 2 × 2 samples"));
        }
        let data = (0..rows)
            .flat_map(|i| (0..cols).map(move |j| [i, j]))
            .map(|p| t.get(&p).map(Number::to_f64).map_err(Error::Tensor))
            .collect::<Result<Vec<_>>>()?;
        Self::new(0..cols, 0..rows, data)
    }
    pub fn x(&self) -> &[f64] {
        &self.x
    }
    pub fn y(&self) -> &[f64] {
        &self.y
    }
    pub fn values(&self) -> &[f64] {
        &self.z
    }
    pub fn shape(&self) -> (usize, usize) {
        (self.x.len(), self.y.len())
    }
    pub fn mesh(&self) -> Mesh {
        let (nx, ny) = self.shape();
        let vertices = self
            .z
            .iter()
            .enumerate()
            .map(|(i, &z)| (self.x[i % nx], self.y[i / nx], z))
            .collect();
        let mut faces = Vec::with_capacity((nx - 1) * (ny - 1) * 2);
        for j in 0..ny - 1 {
            for i in 0..nx - 1 {
                let a = j * nx + i;
                faces.extend([[a, a + 1, a + nx + 1], [a, a + nx + 1, a + nx]]);
            }
        }
        Mesh { vertices, faces }
    }
    /// Bilinear interpolation inside the grid. Masked cells have no value.
    pub fn interpolate(&self, x: f64, y: f64) -> Option<f64> {
        fn bracket(v: &[f64], t: f64) -> Option<(usize, f64)> {
            if !t.is_finite() || t < v[0] || t > v[v.len() - 1] {
                return None;
            }
            let i = (v.partition_point(|&x| x <= t) - 1).min(v.len() - 2);
            Some((i, (t - v[i]) / (v[i + 1] - v[i])))
        }
        let (i, u) = bracket(&self.x, x)?;
        let (j, v) = bracket(&self.y, y)?;
        let n = self.x.len();
        let a = i + j * n;
        let lo = (1. - u) * self.z[a] + u * self.z[a + 1];
        let hi = (1. - u) * self.z[a + n] + u * self.z[a + n + 1];
        let z = lo * (1. - v) + hi * v;
        z.is_finite().then_some(z)
    }

    pub fn range(&self) -> Result<Domain> {
        range(self.z.iter().copied())
    }
    /// Each grid value colors a cell bounded by adjacent midpoints.
    pub fn cells(&self, palette: Palette) -> Result<Layer> {
        fn edges(axis: &[f64]) -> Vec<f64> {
            let mut out = vec![axis[0] - (axis[1] - axis[0]) * 0.5];
            out.extend(axis.windows(2).map(|w| w[0] * 0.5 + w[1] * 0.5));
            let n = axis.len();
            out.push(axis[n - 1] + (axis[n - 1] - axis[n - 2]) * 0.5);
            out
        }
        let (xs, ys) = (edges(&self.x), edges(&self.y));
        let b = Bounds::new((xs[0], xs[xs.len() - 1]), (ys[0], ys[ys.len() - 1]));
        let d = self.range()?;
        let data = self.z.clone();
        let n = self.x.len();
        Ok(Layer::new(b, move |area| {
            for (k, &v) in data.iter().enumerate() {
                if !v.is_finite() {
                    continue;
                }
                let (i, j) = (k % n, k / n);
                let fill = palette.sample(normalize(d, v));
                area.rect(
                    (xs[i], ys[j]),
                    (xs[i + 1], ys[j + 1]),
                    Paint::fill(fill)
                        .edge(fill, 0.35)
                        .opacity(area.style.opacity),
                );
                area.canvas.tooltip(label(v, 1.));
            }
            Ok(())
        })
        .key(Key::Patch))
    }
}
pub(crate) fn range(values: impl IntoIterator<Item = f64>) -> Result<Domain> {
    let mut d = Domain::empty();
    for x in values {
        d.include(x);
    }
    if d.is_empty() {
        return Err(Error::Empty);
    }
    if !d.span().is_finite() {
        return Err(Error::InvalidRange);
    }
    Ok(d)
}
pub(crate) fn normalize(d: Domain, v: f64) -> f64 {
    if d.span() == 0. {
        0.5
    } else {
        (v - d.lo) / d.span()
    }
}

/// Triangulated scalar field. Faces index into the supplied vertex array.
/// The same geometry is reused by contour and surface artists.
#[derive(Clone, Debug)]
pub struct Mesh {
    pub(crate) vertices: Vec<Point3>,
    pub(crate) faces: Vec<[usize; 3]>,
}
impl Mesh {
    /// Triangulate scattered samples in the xy plane. Duplicate sites are
    /// rejected because a single site cannot carry two independent heights.
    pub fn delaunay(vertices: impl IntoIterator<Item = Point3>) -> Result<Self> {
        let vertices: Vec<_> = vertices.into_iter().collect();
        if vertices.len() < 3 {
            return Err(Error::invalid("triangulation needs at least three samples"));
        }
        let mut sites = Vec::with_capacity(vertices.len());
        let mut unique = std::collections::BTreeSet::new();
        let key = |v: f64| if v == 0. { 0 } else { v.to_bits() };
        for &(x, y, _) in &vertices {
            if !x.is_finite() || !y.is_finite() || !unique.insert((key(x), key(y))) {
                return Err(Error::invalid("sites must be finite and distinct"));
            }
            sites.push(delaunator::Point { x, y });
        }
        let mesh = delaunator::triangulate(&sites);
        if mesh.triangles.is_empty() {
            return Err(Error::invalid("sites are collinear"));
        }
        Self::new(vertices, mesh.triangles.as_chunks::<3>().0.to_vec())
    }

    pub fn new(vertices: Vec<Point3>, faces: Vec<[usize; 3]>) -> Result<Self> {
        if vertices.is_empty() || faces.is_empty() {
            return Err(Error::Empty);
        }
        if vertices
            .iter()
            .any(|&(x, y, _)| !x.is_finite() || !y.is_finite())
        {
            return Err(Error::invalid("mesh coordinates must be finite"));
        }
        for f in &faces {
            if f.iter().any(|&i| i >= vertices.len()) {
                return Err(Error::invalid("mesh vertex index out of bounds"));
            }
            let [a, b, c] = f.map(|i| vertices[i]);
            let cross = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
            if cross == 0. || !cross.is_finite() {
                return Err(Error::invalid("degenerate mesh triangle"));
            }
        }
        Ok(Self { vertices, faces })
    }
    pub fn vertices(&self) -> &[Point3] {
        &self.vertices
    }
    pub fn faces(&self) -> &[[usize; 3]] {
        &self.faces
    }
    pub fn triangles(&self) -> impl Iterator<Item = [Point3; 3]> + '_ {
        self.faces
            .iter()
            .map(|f| f.map(|i| self.vertices[i]))
            .filter(|tri| tri.iter().all(|p| p.2.is_finite()))
    }
    pub fn range(&self) -> Result<Domain> {
        range(self.triangles().flatten().map(|p| p.2))
    }
    pub fn bounds(&self) -> Result<Bounds> {
        let mut b = Bounds::empty();
        for p in self.triangles().flatten() {
            b.include((p.0, p.1));
        }
        if b.x.is_empty() {
            Err(Error::Empty)
        } else {
            Ok(b)
        }
    }
    pub fn triangles_layer(&self, palette: Option<Palette>) -> Result<Layer> {
        let d = self.range()?;
        let mesh = self.clone();
        Ok(Layer::new(self.bounds()?, move |area| {
            for tri in mesh.triangles() {
                let paint = if let Some(colors) = &palette {
                    let z = tri.iter().map(|p| p.2 / 3.).sum();
                    let color = colors.sample(normalize(d, z));
                    Paint::fill(color)
                        .edge(color, 0.35)
                        .opacity(area.style.opacity)
                } else {
                    area.style.stroke()
                };
                area.polygon(tri.map(|p| (p.0, p.1)), paint);
            }
            Ok(())
        }))
    }
}
impl From<&Field> for Mesh {
    fn from(f: &Field) -> Self {
        f.mesh()
    }
}
impl From<&Mesh> for Mesh {
    fn from(m: &Mesh) -> Self {
        m.clone()
    }
}
impl From<Field> for Mesh {
    fn from(f: Field) -> Self {
        f.mesh()
    }
}
