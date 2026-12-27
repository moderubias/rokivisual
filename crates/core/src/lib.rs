#![doc = include_str!("../README.md")]
//! Typed drawing scenes, scales, styles and data adapters for Rokivisual.
#![forbid(unsafe_code)]

mod axis;
mod data;
mod error;
mod scene;
mod style;

pub use axis::*;
pub use data::*;
pub use error::*;
pub use jiff::{
    Timestamp,
    civil::{Date, DateTime},
};
pub use scene::*;
pub use style::*;
