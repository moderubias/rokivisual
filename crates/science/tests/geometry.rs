use kernix::matrix;
use rokivisual_core::Result;
use rokivisual_science::*;

#[test]
fn irregular_grids_and_strided_tensors() -> Result<()> {
    let f = Field::new([0., 1., 4.], [-1., 1.], [-2., -1., 2., 2., 3., 6.])?;
    assert_eq!(f.interpolate(2., 0.5), Some(3.));
    assert_eq!(f.interpolate(4., 1.), Some(6.));
    assert_eq!(f.interpolate(4.01, 1.), None);
    let z = matrix![0.,1.,2.;3.,4.,5.].unwrap();
    let g = Field::from_tensor(&z.transpose().unwrap())?;
    assert_eq!(g.shape(), (2, 3));
    assert_eq!(g.values(), [0., 3., 1., 4., 2., 5.]);
    assert!(Field::new([1, 0], [0, 1], [0., 2., 3., 4.]).is_err());
    Ok(())
}

#[test]
fn contours_of_plane_match_analytic_intersections() -> Result<()> {
    let f = Field::sample(-1.0..=1., -1.0..=1., (5, 7), |x, y| x + 2. * y)?;
    let mesh = f.mesh();
    assert_eq!(mesh.faces().len(), 48);
    let lines = mesh.isolines([-1., 0., 1.25])?;
    for l in lines {
        assert!(!l.segments.is_empty());
        for [(a, b), (x, y)] in l.segments {
            assert!((a + 2. * b - l.level).abs() < 1e-12);
            assert!((x + 2. * y - l.level).abs() < 1e-12);
        }
    }
    assert!(mesh.isolines([2., 1.]).is_err());
    assert!(Mesh::new(vec![(0., 0., 1.)], vec![[0, 1, 2]]).is_err());
    assert!(
        Mesh::new(
            vec![(0., 0., 1.), (1., 0., 2.), (2., 0., 0.)],
            vec![[0, 1, 2]]
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn circular_streamline_closes_with_small_radius_error() -> Result<()> {
    let v = VectorField::sample(-2.0..=2., -2.0..=2., (12, 12), |x, y| (-y, x))?;
    let path = v.trace((1., 0.), 0.04, 1000)?;
    assert!((150..165).contains(&path.len()));
    for (x, y) in path {
        assert!((x.hypot(y) - 1.).abs() < 1e-7);
    }
    assert!(v.streamlines(0).is_err());
    assert!(v.trace((1., 0.), 0., 100).is_err());
    Ok(())
}

#[test]
fn triangulation_covers_the_hull_and_rejects_repeated_sites() -> Result<()> {
    let sites = [
        (0., 0., 0.),
        (1., 0., 1.),
        (1., 1., 2.),
        (0., 1., 1.),
        (0.5, 0.5, 1.),
    ];
    let m = Mesh::delaunay(sites)?;
    assert_eq!(m.faces().len(), 4);
    let area: f64 = m
        .triangles()
        .map(|[a, b, c]| ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs() / 2.)
        .sum();
    assert!((area - 1.).abs() < 1e-12);
    assert!(Mesh::delaunay([sites[0], sites[1], sites[0]]).is_err());
    Ok(())
}
