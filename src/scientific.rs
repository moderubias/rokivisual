use crate::{Chart, Colorbar, chart};
use rokivisual_core::*;
use rokivisual_science::{
    self as sci, Field, Levels, Mark3, Mesh, Point3, Spatial, Vector, VectorField,
};

fn field_axes() -> Chart {
    chart()
        .x_axis(Axis::new().padding(0.))
        .y_axis(Axis::new().padding(0.))
        .grid_lines(GridLines::None)
}
/// Color rectilinear cells with the default Viridis gradient.
pub fn pcolormesh(field: &Field) -> Chart {
    cells(field, Palette::viridis())
}
/// Draw midpoint-bounded field cells with a specific palette.
pub fn cells(field: &Field, palette: Palette) -> Chart {
    let d = match field.range() {
        Ok(d) => d,
        Err(e) => return chart().fail(e),
    };
    field_axes()
        .try_layer(field.cells(palette.clone()))
        .colorbar(Colorbar::new(palette, d.lo, d.hi))
}
/// Extract piecewise-linear isolines on a scalar field or triangle mesh.
pub fn contour(mesh: impl Into<Mesh>, levels: impl Into<Levels>) -> Chart {
    let mesh = mesh.into();
    field_axes()
        .try_layer(mesh.contour(levels, Some(Palette::viridis())))
        .width(1.45)
}
/// Fill the regions between consecutive contour levels.
pub fn contourf(mesh: impl Into<Mesh>, levels: impl Into<Levels>) -> Chart {
    filled_contours(mesh, levels, Palette::viridis())
}
/// Fill contour bands with an explicit palette and colorbar.
pub fn filled_contours(
    mesh: impl Into<Mesh>,
    levels: impl Into<Levels>,
    palette: Palette,
) -> Chart {
    let mesh = mesh.into();
    let d = match mesh.range() {
        Ok(d) => d,
        Err(e) => return chart().fail(e),
    };
    field_axes()
        .try_layer(mesh.contourf(levels, palette.clone()))
        .colorbar(Colorbar::new(palette, d.lo, d.hi))
}
/// Outline each triangle of an irregular mesh.
pub fn triplot(mesh: &Mesh) -> Chart {
    chart().try_layer(mesh.triangles_layer(None)).width(1.)
}
/// Color mesh faces by the mean of their vertex values.
pub fn tripcolor(mesh: &Mesh, palette: Palette) -> Chart {
    let d = match mesh.range() {
        Ok(d) => d,
        Err(e) => return chart().fail(e),
    };
    field_axes()
        .try_layer(mesh.triangles_layer(Some(palette.clone())))
        .colorbar(Colorbar::new(palette, d.lo, d.hi))
}
/// Draw displacement arrows from (x, y, dx, dy) samples.
pub fn quiver(vectors: impl IntoIterator<Item = Vector>) -> Chart {
    chart().quiver(vectors, 1.)
}
/// Trace streamlines through a vector field with the supplied seed density.
pub fn streamplot(field: &VectorField, density: usize) -> Chart {
    field_axes().streamplot(field, density)
}

impl Chart {
    /// Extract piecewise-linear isolines on a scalar field or triangle mesh.
    pub fn contour(self, mesh: impl Into<Mesh>, levels: impl Into<Levels>) -> Self {
        self.try_layer(mesh.into().contour(levels, None)).width(1.1)
    }
    /// Fill the regions between consecutive contour levels.
    pub fn contourf(
        self,
        mesh: impl Into<Mesh>,
        levels: impl Into<Levels>,
        palette: Palette,
    ) -> Self {
        self.try_layer(mesh.into().contourf(levels, palette))
    }
    /// Draw displacement arrows from (x, y, dx, dy) samples.
    pub fn quiver(self, vectors: impl IntoIterator<Item = Vector>, scale: f64) -> Self {
        self.try_layer(sci::quiver(vectors.into_iter().collect(), scale))
            .width(1.35)
    }
    /// Trace streamlines through a vector field with the supplied seed density.
    pub fn streamplot(self, field: &VectorField, density: usize) -> Self {
        self.try_layer(field.streamlines(density)).width(1.15)
    }
    /// Remove the right-side scalar scale.
    pub fn hide_colorbar(mut self) -> Self {
        self.body.colorbar = None;
        self
    }
}

/// Project a height-colored surface from a field or triangle mesh.
pub fn surface(mesh: impl Into<Mesh>) -> Chart<Spatial> {
    Chart::new(Spatial::from_mesh(&mesh.into(), false))
}
/// Project the rows and columns of a rectilinear field as line segments.
pub fn wireframe(field: &Field) -> Chart<Spatial> {
    Chart::new(Spatial::wireframe(field)).width(1.)
}
/// Draw an ordered trajectory through triples of coordinates.
pub fn plot3d(points: impl IntoIterator<Item = Point3>) -> Chart<Spatial> {
    Chart::new(Spatial::default()).add_3d(points, Mark3::Line)
}
/// Draw depth-ordered 3D points.
pub fn scatter3d(points: impl IntoIterator<Item = Point3>) -> Chart<Spatial> {
    Chart::new(Spatial::default()).add_3d(points, Mark3::Points)
}
/// Connect each 3D point to the z = 0 plane.
pub fn stem3d(points: impl IntoIterator<Item = Point3>) -> Chart<Spatial> {
    Chart::new(Spatial::default()).add_3d(points, Mark3::Stems)
}
/// Draw columns of width 0.7 in x and y from z = 0 to each height.
pub fn bar3d(points: impl IntoIterator<Item = Point3>) -> Chart<Spatial> {
    Chart::new(Spatial::default()).add_3d(points, Mark3::Bars)
}
/// Draw unit cubes at integer coordinates, eliminating shared faces.
pub fn voxels(cells: impl IntoIterator<Item = (i32, i32, i32)>) -> Chart<Spatial> {
    Chart::new(Spatial::voxels(cells))
}
/// Draw spatial vectors supplied as pairs of origin and displacement.
pub fn quiver3d(vectors: impl IntoIterator<Item = (Point3, Point3)>) -> Chart<Spatial> {
    let mut scene = Spatial::default();
    for (p, (dx, dy, dz)) in vectors {
        scene.segment(p, (p.0 + dx, p.1 + dy, p.2 + dz), true);
    }
    Chart::new(scene)
}
impl Chart<Spatial> {
    /// Overlay another set of triples within the same camera and coordinate system.
    pub fn add_3d(mut self, points: impl IntoIterator<Item = Point3>, kind: Mark3) -> Self {
        self.body.add(points, kind);
        self
    }
    /// Camera azimuth and elevation, in degrees.
    pub fn view(mut self, azimuth: f64, elevation: f64) -> Self {
        self.body.azimuth = azimuth;
        self.body.elevation = elevation;
        self
    }
    /// Set positive relative lengths of the three normalized axes.
    pub fn box_aspect(mut self, aspect: Point3) -> Self {
        self.body.aspect = aspect;
        self
    }
    /// Toggle the 3D box, coordinate labels and grid.
    pub fn axes(mut self, show: bool) -> Self {
        self.body.axes = show;
        self
    }
    /// Name the three spatial axes in x, y, z order.
    pub fn axis_labels(
        mut self,
        x: impl Into<String>,
        y: impl Into<String>,
        z: impl Into<String>,
    ) -> Self {
        self.body.labels = [x.into(), y.into(), z.into()];
        self
    }
    /// Override height coloring with a single color.
    pub fn color(mut self, c: impl Into<Color>) -> Self {
        self.body.color = Some(c.into());
        self
    }
    /// Stroke each face boundary using this color.
    pub fn edge_color(mut self, c: impl Into<Color>) -> Self {
        self.body.edge = Some(c.into());
        self
    }
    /// Set line and explicit face-edge stroke width.
    pub fn width(mut self, px: f64) -> Self {
        self.body.width = px;
        self
    }
    /// Set the symbol shape for points and stem tips.
    pub fn marker(mut self, marker: Marker) -> Self {
        self.body.marker = marker;
        self
    }
    /// Set the symbol radius in logical pixels.
    pub fn marker_size(mut self, px: f64) -> Self {
        self.body.radius = px;
        self
    }
    /// Set primitive opacity from zero to one.
    pub fn opacity(mut self, a: f64) -> Self {
        self.body.opacity = a;
        self
    }
    /// Select a palette for mapping z coordinates to color.
    pub fn colormap(mut self, palette: Palette) -> Self {
        self.body.palette = Some(palette);
        self
    }
    /// Toggle the height color scale.
    pub fn colorbar(mut self, on: bool) -> Self {
        self.body.colorbar = on;
        self
    }
}

/// Draw wind barbs pointing toward the source of each velocity vector.
pub fn barbs(vectors: impl IntoIterator<Item = Vector>) -> Chart {
    chart()
        .x_axis(Axis::new().padding(0.16))
        .y_axis(Axis::new().padding(0.16))
        .barbs(vectors, 26.)
}
impl Chart {
    /// Draw wind barbs pointing toward the source of each velocity vector.
    pub fn barbs(self, vectors: impl IntoIterator<Item = Vector>, length: f64) -> Self {
        self.try_layer(sci::barbs(vectors.into_iter().collect(), length))
            .width(1.35)
    }
}
/// Span corresponding pairs of two spatial curves with a ribbon.
pub fn fill_between3d(lower: impl AsRef<[Point3]>, upper: impl AsRef<[Point3]>) -> Chart<Spatial> {
    let mut scene = Spatial::default();
    scene.error = scene.ribbon(lower.as_ref(), upper.as_ref()).err();
    Chart::new(scene)
}
