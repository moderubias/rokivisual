use rokivisual_core::Point;

/// Squared distance to a finite segment. Checking the endpoints matters
/// when a parametric line doubles back along its own chord.
fn distance(p: Point, a: Point, b: Point) -> f64 {
    let (u, v) = (p.0 - a.0, p.1 - a.1);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let norm = dx * dx + dy * dy;
    if norm == 0. {
        return u * u + v * v;
    }
    let t = ((dx * u + dy * v) / norm).clamp(0., 1.);
    (u - t * dx).powi(2) + (v - t * dy).powi(2)
}

/// Iterative Douglas–Peucker in logical pixels. Independent 512-edge
/// chunks bound worst-case work on high-frequency or adversarial inputs.
pub(crate) fn simplify(line: &mut Vec<Point>, tolerance: f64) {
    if line.len() <= 2 || tolerance <= 0. {
        return;
    }
    let mut keep = vec![false; line.len()];
    let mut ranges = Vec::new();
    let last = line.len() - 1;
    keep[0] = true;
    for start in (0..last).step_by(512) {
        let end = (start + 512).min(last);
        keep[end] = true;
        ranges.push((start, end));
        while let Some((a, b)) = ranges.pop() {
            let mut best = None;
            let mut limit = tolerance * tolerance;
            for i in a + 1..b {
                let d = distance(line[i], line[a], line[b]);
                if !d.is_finite() {
                    return;
                }
                if d > limit {
                    best = Some(i);
                    limit = d;
                }
            }
            if let Some(i) = best {
                keep[i] = true;
                ranges.push((a, i));
                ranges.push((i, b));
            }
        }
    }
    let mut mask = keep.into_iter();
    line.retain(|_| mask.next().unwrap_or(true));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screen_error_preserves_features_and_endpoints() {
        let points: Vec<_> = (0..5000)
            .map(|i| {
                let x = i as f64 / 10.;
                (
                    x,
                    if i == 2001 {
                        300.
                    } else {
                        (x / 8.).sin() * 20.
                    },
                )
            })
            .collect();
        let mut simplified = points.clone();
        simplify(&mut simplified, 0.1);
        assert!(simplified.len() < points.len() / 5);
        assert_eq!(simplified.first(), points.first());
        assert_eq!(simplified.last(), points.last());
        assert!(simplified.contains(&points[2001]));
        let mut i = 0;
        for p in points {
            while p.0 > simplified[i + 1].0 {
                i += 1;
            }
            assert!(distance(p, simplified[i], simplified[i + 1]) <= 0.1_f64.powi(2));
        }
    }
    #[test]
    fn degenerate_segments_and_reversals() {
        let mut closed = vec![(0., 0.), (1., 0.), (10., 0.), (0., 0.)];
        simplify(&mut closed, 0.1);
        assert_eq!(closed, [(0., 0.), (10., 0.), (0., 0.)]);
        let mut input = vec![(0., 0.); 620];
        simplify(&mut input, 0.);
        assert_eq!(input.len(), 620);
        simplify(&mut input, 0.1);
        assert_eq!(input.len(), 3);
    }
}
