//! Compiled Slint UI module for Stremio Lightning.
//!
//! Kept in its own workspace crate so Rust-only edits in `stremio-lightning` reuse the cached
//! generated Slint code instead of recompiling all 97 `.slint` files on every build.
#![allow(clippy::all)]

slint::include_modules!();
