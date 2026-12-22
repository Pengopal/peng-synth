//! The only part of the project that knows it runs in a browser.
use wasm_bindgen::prelude::wasm_bindgen;

/// The engine's version.
#[wasm_bindgen]
pub fn version() -> String {
    peng_synth_engine::VERSION.to_owned()
}
