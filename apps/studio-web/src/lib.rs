//! Print Forge Studio: the editor's JSON API, built on Laravel for Rust.
//!
//! Every check that decides whether a job is printable and every PDF it
//! produces goes through `print_forge_application::render`, the same
//! orchestration as `print-forge render`, so the editor can never disagree
//! with the CLI.

pub mod actions;
mod app;
pub mod config;
mod console;
pub mod http;
pub mod models;
pub mod routes;
pub mod support;
pub mod testing;

pub use app::{configure, create};
