#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod axes;
mod bars;
mod grid;
mod heatmap;
mod network;
mod output;
mod radial;
mod records;
pub use radial::*;
pub use rokivisual_plot::{Pie, Polar, RadialMark};

pub use axes::*;
pub use bars::*;
pub use grid::{Grid, Note, grid, note};
pub use heatmap::*;
pub use network::*;
pub use output::Chart;
pub use records::{Facets, Records, records};
pub use rokivisual_core::*;
pub use rokivisual_plot as layers;
pub use rokivisual_plot::{
    Annotation, Bar, BarMode, Bounds, Cartesian, Colorbar, Key, Layer, PlotArea, Step, Style,
};
pub use rokivisual_render as render;
pub use {kernix, nodix};

/// Constructors and commonly used style types.
pub mod prelude {
    pub use crate::animation;
    pub use crate::{
        Anchor, Annotation, Axis, Bar, BarMode, Bounds, Chart, Color, Colorbar, Dash, Format,
        GridLines, Layer, Legend, Marker, NetworkLayout, Paint, Palette, Rect, Scale, Step, Style,
        Theme, area, bar_groups, barh, bars, bubble, chart, curve, date, errorbar, eventplot,
        fill_between, grid, grouped_bars, heatmap, heatmap_rows, line, network, note, plot,
        plot_columns, records, scatter, scatter_map, stacked_bars, stackplot, stem, step,
    };
    #[cfg(feature = "stats")]
    pub use crate::{
        BinShape, Bins, Bootstrap, Distance, Distribution, Estimator, Hist, Interval, Kde, Kde2d,
        Linkage, Stat, barplot, binned, boxenplot, boxplot, clustermap, corrplot, ecdf, hexbin,
        hist, hist2d, histogram, jointplot, kde, pairplot, pointplot, regplot, regression,
        residplot, stripplot, swarmplot, violinplot,
    };
    #[cfg(feature = "finance")]
    pub use crate::{Candle, CandleKind, CandleStyle, candlestick, market, ohlc, volume};
    #[cfg(feature = "science")]
    pub use crate::{
        Field, Levels, Mark3, Mesh, VectorField, bar3d, barbs, cells, contour, contourf,
        fill_between3d, filled_contours, linspace, pcolormesh, plot3d, quiver, quiver3d, scatter3d,
        stem3d, streamplot, surface, tripcolor, triplot, voxels, wireframe,
    };
    pub use crate::{countplot, stairs, timeline, waterfall};
    #[cfg(all(feature = "science", feature = "stats"))]
    pub use crate::{density2d, kde2d};
    pub use crate::{donut, pie, polar, polar_bars, polar_scatter, radar};
    #[cfg(feature = "images")]
    pub use crate::{imshow, rgba};
}

#[cfg(feature = "finance")]
mod market;
#[cfg(feature = "finance")]
pub use finance::{Candle, CandleKind, CandleStyle};
#[cfg(feature = "finance")]
pub use market::*;
#[cfg(feature = "finance")]
pub use rokivisual_finance as finance;

#[cfg(feature = "stats")]
mod statistical;
#[cfg(feature = "stats")]
pub use rokivisual_stats as stats;
#[cfg(feature = "stats")]
pub use statistical::*;
#[cfg(feature = "stats")]
pub use stats::{
    BinShape, Bins, Bootstrap, Distance, Distribution, Estimator, Hist, Interval, Kde, Kde2d,
    Linkage, Stat,
};
#[cfg(feature = "science")]
mod scientific;
#[cfg(feature = "science")]
pub use rokivisual_science as science;
#[cfg(feature = "science")]
pub use science::{Field, Levels, Mark3, Mesh, Point3, Spatial, Vector, VectorField, linspace};
#[cfg(feature = "science")]
pub use scientific::*;

pub use render::Animation;

/// Generate one chart per frame. Use explicit axis limits for a stationary viewport.
pub fn animation<T: Draw>(
    frames: usize,
    make: impl Fn(usize) -> Chart<T>,
) -> Animation<impl Fn(usize) -> Result<Scene>> {
    Animation::new(frames, move |i| make(i).scene())
}

#[cfg(feature = "images")]
mod image;
#[cfg(feature = "images")]
pub use image::{Image, imshow, rgba};

/// Runnable recipes and conventions for data, styling, and output.
#[doc=include_str!("../docs/guide.md")]
pub mod guide {}
