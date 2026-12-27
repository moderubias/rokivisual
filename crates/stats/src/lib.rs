#![doc = include_str!("../README.md")]
//! Statistical estimators and distribution layers for Rokivisual.
#![forbid(unsafe_code)]
mod category;
mod distribution;
mod estimate;
pub use category::*;
pub use distribution::*;
pub use estimate::*;

mod binned;
pub use binned::*;

mod cluster;
pub use cluster::*;

mod density2d;
pub use density2d::*;
