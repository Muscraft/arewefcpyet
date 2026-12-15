//! Reconstructs FCPs from rfcbot's comments on GitHub.
//!
//! rfcbot's own comments are the authority:
//! they reflect its permission checks and deduplication,
//! which replaying `@rfcbot` commands could not reproduce.
//! People's command comments are read only to fill in
//! what rfcbot leaves out, such as who raised a concern and when.

pub mod bot;
pub mod command;
