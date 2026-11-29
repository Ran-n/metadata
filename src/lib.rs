// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/26 08:21:16.804473
//+ Revised: 	2026/11/26 23:43:15.815125
// -----------------------------------------------------------------------------

//! Create, view, update and delete the author and date header at the top of a source file.
//!
//! The layers, and what each may use (checked by `tests/layers.rs`):
//! - [`app`]: the composition root; uses every layer.
//! - [`cli`]: flags, their meaning and the help text; uses [`model`] for the list of file types.
//! - [`model`]: headers and file types as pure text rules; uses only itself.
//! - [`platform`]: the filesystem and the clock; uses no other layer.

pub mod app;
pub mod cli;
pub mod model;
pub mod platform;
