//! WebAssembly entry point. All application logic is written in Rust.

mod api;
mod app;
mod components;
mod state;
mod views;

use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn run() {
    app::mount();
}
