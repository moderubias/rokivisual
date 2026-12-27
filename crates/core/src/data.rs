use crate::{Error, Result};
#[cfg(feature = "kernix")]
use kernix::TensorInput;

/// Numeric coordinates are represented as f64 in the chart.
pub trait Number: Copy {
    fn to_f64(self) -> f64;
}

macro_rules! numbers {
    ($($t:ty),*) => {$(
        impl Number for $t {
            fn to_f64(self) -> f64 { self as f64 }
        }
    )*};
}
numbers!(
    f32, f64, i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
);

impl<T: Number> Number for &T {
    fn to_f64(self) -> f64 {
        (*self).to_f64()
    }
}

/// One value (x = index) or an explicit (x, y) pair.
pub trait Sample {
    fn point(self, index: usize) -> (f64, f64);
}

impl<T: Number> Sample for T {
    fn point(self, index: usize) -> (f64, f64) {
        (index as f64, self.to_f64())
    }
}

impl<X: Number, Y: Number> Sample for (X, Y) {
    fn point(self, _: usize) -> (f64, f64) {
        (self.0.to_f64(), self.1.to_f64())
    }
}

impl<X: Number, Y: Number> Sample for &(X, Y) {
    fn point(self, index: usize) -> (f64, f64) {
        (*self).point(index)
    }
}

// Disjoint markers let Rust infer the input form even if upstream crates
// add IntoIterator implementations for tuples or tensors in the future.
pub struct Samples;
#[cfg(feature = "kernix")]
pub struct Vector<T>(std::marker::PhantomData<T>);

/// Input to `plot`. The input kind K is inferred.
pub trait PlotData<K> {
    fn points(self) -> Result<Vec<(f64, f64)>>;
}

impl<I: IntoIterator<Item: Sample>> PlotData<Samples> for I {
    fn points(self) -> Result<Vec<(f64, f64)>> {
        Ok(self
            .into_iter()
            .enumerate()
            .map(|(i, v)| v.point(i))
            .collect())
    }
}

/// A numeric column for `line`, `scatter` or `bars`.
pub trait Column<K> {
    fn values(self) -> Result<impl Iterator<Item = Result<f64>>>;
}

impl<I: IntoIterator<Item: Number>> Column<Samples> for I {
    fn values(self) -> Result<impl Iterator<Item = Result<f64>>> {
        Ok(self.into_iter().map(|v| Ok(v.to_f64())))
    }
}

#[cfg(feature = "kernix")]
impl<'a, T: Number + 'a, A: TensorInput<T>> Column<Vector<T>> for &'a A {
    fn values(self) -> Result<impl Iterator<Item = Result<f64>>> {
        let &[n] = self.dims() else {
            return Err(Error::Rank {
                expected: 1,
                actual: self.dims().len(),
            });
        };
        let slice = self.as_c_contiguous_slice();
        if let Some(v) = slice {
            check_len(n, v.len(), "tensor elements")?;
        }
        Ok((0..n).map(move |i| {
            if let Some(v) = slice {
                Ok(v[i].to_f64())
            } else {
                self.get(&[i]).map(Number::to_f64).map_err(Error::Tensor)
            }
        }))
    }
}

impl<K, L, X: Column<K>, Y: Column<L>> PlotData<(K, L)> for (X, Y) {
    fn points(self) -> Result<Vec<(f64, f64)>> {
        let (mut x, mut y) = (self.0.values()?, self.1.values()?);
        let capacity = x.size_hint().0.min(y.size_hint().0);
        let mut points = Vec::new();
        points
            .try_reserve(capacity)
            .map_err(|_| Error::invalid("columns are too large to plot"))?;
        loop {
            match (x.next(), y.next()) {
                (Some(a), Some(b)) => points.push((a?, b?)),
                (None, None) => return Ok(points),
                (a, _) => {
                    return Err(Error::Length {
                        paired: points.len(),
                        longer: if a.is_some() { "x" } else { "y" },
                    });
                }
            }
        }
    }
}

#[cfg(feature = "kernix")]
impl<'a, T: Number + 'a, A: TensorInput<T>> PlotData<Vector<T>> for &'a A {
    fn points(self) -> Result<Vec<(f64, f64)>> {
        self.values()?
            .enumerate()
            .map(|(i, v)| Ok((i as f64, v?)))
            .collect()
    }
}

/// Resolve a possibly strided or borrowed numeric column.
pub fn values<K>(data: impl Column<K>) -> Result<Vec<f64>> {
    data.values()?.collect()
}

/// Preserve alignment when adding a third or fourth variable to a series.
pub fn check_len(n: usize, actual: usize, name: &'static str) -> Result<()> {
    if n == actual {
        Ok(())
    } else {
        Err(Error::invalid(format!("expected {n} {name}, got {actual}")))
    }
}

/// Optional measurements become gaps instead of shifting the following points.
impl<T: Number> Number for Option<T> {
    fn to_f64(self) -> f64 {
        self.map_or(f64::NAN, Number::to_f64)
    }
}
