// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/26 08:21:17.009438
//+ Revised: 	2026/11/28 19:25:50.520920
// -----------------------------------------------------------------------------

//! Headers and file types as pure text rules: no filesystem, clock or terminal.
//!
//! - [`text`]: a file's lines with their own line endings, BOM and final newline.
//! - [`author`]: who a new header names: `METADATA_AUTHOR`, else the settings file.
//! - [`config`]: the settings file's text.
//! - [`gitconfig`]: a repository's git name and email, from its config text.
//! - [`filetype`]: which header style each file extension gets.
//! - [`header`]: viewing, creating, updating and deleting a header in a [`text::Text`].

pub mod author;
pub mod config;
pub mod filetype;
pub mod gitconfig;
pub mod header;
pub mod text;
