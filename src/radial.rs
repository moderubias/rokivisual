use crate::Chart;
use rokivisual_core::*;
use rokivisual_plot::{Pie, Polar, RadialMark, Style};

/// Draw nonnegative shares with a common total and clockwise angles.
pub fn pie<K>(labels: impl IntoIterator<Item: ToString>, data: impl Column<K>) -> Chart<Pie> {
    let names: Vec<_> = labels.into_iter().map(|x| x.to_string()).collect();
    let data = values(data).and_then(|v| {
        check_len(names.len(), v.len(), "sector values")?;
        Ok(names.into_iter().zip(v).collect())
    });
    Chart::new(Pie::new(data))
}
/// Draw shares with a central hole of 58% of the outer radius.
pub fn donut<K>(labels: impl IntoIterator<Item: ToString>, data: impl Column<K>) -> Chart<Pie> {
    pie(labels, data).hole(0.58)
}
impl Chart<Pie> {
    /// Set the inner-to-outer radius ratio in the half-open interval 0..1.
    pub fn hole(mut self, fraction: f64) -> Self {
        self.body.hole = fraction;
        self
    }
    /// Offset each slice radially by a fraction of the outer radius.
    pub fn explode(mut self, offsets: impl IntoIterator<Item = f64>) -> Self {
        self.body.explode = offsets.into_iter().collect();
        self
    }
    /// Set the angular origin in degrees.
    pub fn start_angle(mut self, degrees: f64) -> Self {
        self.body.angle = degrees;
        self
    }
    /// Place a label inside the central hole of a donut.
    pub fn center_text(mut self, text: impl Into<String>) -> Self {
        self.body.center = text.into();
        self
    }
    /// Enable or suppress percentage labels on sufficiently large sectors.
    pub fn percentages(mut self, on: bool) -> Self {
        self.body.show_values = on;
        self
    }
    /// Set the number of fractional digits in sector percentages.
    pub fn precision(mut self, digits: usize) -> Self {
        self.body.precision = digits;
        self
    }
    /// Enable or suppress the sector legend.
    pub fn show_legend(mut self, on: bool) -> Self {
        self.body.show_legend = on;
        self
    }
}

/// Angles in radians, increasing counterclockwise from the positive x direction.
pub fn polar<X, Y>(theta: impl Column<X>, radius: impl Column<Y>) -> Chart<Polar> {
    Chart::new(Polar::default()).line(theta, radius)
}
/// Draw points at angles in radians and nonnegative radii.
pub fn polar_scatter<X, Y>(theta: impl Column<X>, radius: impl Column<Y>) -> Chart<Polar> {
    Chart::new(Polar::default()).scatter(theta, radius)
}
/// Draw wedges centered at the given radian angles with a common angular width.
pub fn polar_bars<X, Y>(theta: impl Column<X>, radius: impl Column<Y>, width: f64) -> Chart<Polar> {
    Chart::new(Polar::default()).bars(theta, radius, width)
}
/// Draw a closed profile with one nonnegative value per named spoke.
pub fn radar<K>(labels: impl IntoIterator<Item: ToString>, values: impl Column<K>) -> Chart<Polar> {
    let body = Polar {
        spokes: labels.into_iter().map(|s| s.to_string()).collect(),
        angle: 90.,
        clockwise: true,
        ..Default::default()
    };
    Chart::new(body).radar(values)
}
impl Chart<Polar> {
    /// Draw a closed profile with one nonnegative value per named spoke.
    pub fn radar<K>(mut self, data: impl Column<K>) -> Self {
        let n = self.body.spokes.len();
        let points = values(data).and_then(|v| {
            check_len(n, v.len(), "radar values")?;
            Ok(v.into_iter()
                .enumerate()
                .map(|(i, r)| (i as f64 * std::f64::consts::TAU / n as f64, r))
                .collect())
        });
        self.body.push(RadialMark::Radar, points);
        self
    }
    /// Connect the polar samples in order. Supply angles in radians.
    pub fn line<X, Y>(mut self, theta: impl Column<X>, radius: impl Column<Y>) -> Self {
        self.body.push(RadialMark::Line, (theta, radius).points());
        self
    }
    /// Draw an additional series of polar markers.
    pub fn scatter<X, Y>(mut self, theta: impl Column<X>, radius: impl Column<Y>) -> Self {
        self.body.push(RadialMark::Dots, (theta, radius).points());
        self
    }
    /// Add polar bars with angular width in radians.
    pub fn bars<X, Y>(mut self, theta: impl Column<X>, radius: impl Column<Y>, width: f64) -> Self {
        self.body
            .push(RadialMark::Bar(width), (theta, radius).points());
        self
    }
    /// Set the number of radial grid subdivisions.
    pub fn rings(mut self, n: usize) -> Self {
        self.body.rings = n;
        self
    }
    /// Set the direction of increasing angles.
    pub fn clockwise(mut self, on: bool) -> Self {
        self.body.clockwise = on;
        self
    }
    /// Set the angular origin in degrees.
    pub fn start_angle(mut self, degrees: f64) -> Self {
        self.body.angle = degrees;
        self
    }
    /// Set the outer radial limit for all series.
    pub fn radius(mut self, max: f64) -> Self {
        self.body.max = Some(max);
        self
    }
    fn radial_style(mut self, update: impl FnOnce(&mut Style)) -> Self {
        if let Some(s) = self.body.series.last_mut() {
            update(&mut s.style);
        }
        self
    }
    /// Name the last radial series for the legend.
    pub fn label(self, name: impl Into<String>) -> Self {
        self.radial_style(|s| s.label = name.into())
    }
    /// Set the last radial series' primary color.
    pub fn color(self, color: impl Into<Color>) -> Self {
        self.radial_style(|s| s.color = Some(color.into()))
    }
    /// Set radial series opacity in the closed interval from zero to one.
    pub fn opacity(self, a: f64) -> Self {
        self.radial_style(|s| s.opacity = Some(a))
    }
    /// Set the last radial series' symbol shape.
    pub fn marker(self, m: Marker) -> Self {
        self.radial_style(|s| s.marker = Some(m))
    }
    /// Set stroke width in logical pixels.
    pub fn width(self, w: f64) -> Self {
        self.radial_style(|s| s.width = Some(w))
    }
    /// Replace the last radial series' style overrides.
    pub fn style(self, style: Style) -> Self {
        self.radial_style(|s| *s = style)
    }
}
