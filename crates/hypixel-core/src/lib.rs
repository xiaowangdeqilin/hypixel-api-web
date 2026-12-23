//! Pure-Rust domain models, leveling curves, NBT parsing and analytics for Hypixel API.
//! Compiles both natively (for unit tests) and to `wasm32-unknown-unknown`.

pub mod analytics;
pub mod format;
pub mod leveling;
pub mod models;
pub mod nbt;

pub use models::*;
