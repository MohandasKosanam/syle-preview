#![cfg(windows)]
//! Checked Windows filesystem and installed digest services for Syle.

mod digest;
mod project;
pub mod stage;
pub use digest::sha256;
pub use project::{
    LaunchProject, PackageProject, formatter_input, formatter_unchanged, project_loader,
};
