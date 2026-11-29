/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:16.749193
+ Revised: 	2026/11/29 20:09:34.518638
*/

//! The updater: checks GitHub and GitLab for a newer release, proves a download genuine with its signed statement
//! and checksum before it is installed, and puts it in place of the running program.
//!
//! - [`check`]: which build this is, the forges, the check and when checks last happened.
//! - [`download`]: the verified download.
//! - [`command`]: `--update`, `--update check` and `--update skip`.
//! - [`notice`]: the daily check that runs alongside other commands, in a terminal only.
//! - [`messages`]: the status lines and the reasons an update failed.
//!
//! A build from source (one without a release target compiled in) never checks or replaces itself.

mod check;
mod command;
mod download;
mod messages;
mod notice;

pub(super) use check::{Build, Setup, build, build_line, check};
pub(super) use command::update;
pub(super) use messages::{SOURCE_BUILD, UpdateError, status_line};
pub(super) use notice::{finish, start};
