//! Zero-copy `Float64Array` views over WASM linear memory for Three.js and
//! uPlot (ARCHITECTURE.md §5, `buffers.rs`).
//!
//! The solve results live in WASM linear memory; the web worker reads them
//! through [`js_sys::Float64Array::view`] without any serialization or copy
//! (the "zero-copy" edge of the §4 pipeline). When the UI needs the data on
//! the main thread, the worker copies into a transferable `ArrayBuffer`.

/// Marker trait for flat `f64` stores that can be viewed as typed arrays.
pub trait Float64View {
    /// Backing slice in WASM linear memory.
    fn as_slice(&self) -> &[f64];

    /// Zero-copy typed-array view over the backing slice.
    ///
    /// An empty result is a legitimate state (a model with no beams, a
    /// pattern with no envelope): the method returns a zero-length
    /// `Float64Array` rather than panicking the WASM shell.
    ///
    /// # Safety
    ///
    /// The returned `Float64Array` aliases WASM linear memory; it stays
    /// valid only while this object is alive and not mutated.
    fn view(&self) -> js_sys::Float64Array {
        let slice = self.as_slice();
        // SAFETY: the aliasing rules are documented on this method; the
        // caller keeps the owner alive for the lifetime of the view. An
        // empty slice yields a zero-length view, which is well defined.
        unsafe { js_sys::Float64Array::view(slice) }
    }
}

impl Float64View for Vec<f64> {
    fn as_slice(&self) -> &[f64] {
        self.as_slice()
    }
}

// Typed-array views only exist under WASM; the host build just checks types.
#[cfg(all(test, target_arch = "wasm32"))]
mod tests {
    use super::*;

    #[test]
    fn view_covers_the_whole_buffer() {
        let data = vec![1.0, 2.0, 3.0];
        let array = data.view();
        assert_eq!(array.length() as usize, 3);
    }

    #[test]
    fn empty_buffer_yields_zero_length_view() {
        let data: Vec<f64> = Vec::new();
        let array = data.view();
        assert_eq!(array.length() as usize, 0);
    }
}
