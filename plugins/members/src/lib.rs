//! Members of a site.
//!
//! People join, sign in, and leave on the site itself, through the public API. This plugin
//! is where administrators look after them. Administrators are no members.

mod digest;
mod joining;
mod leaving;
pub mod models;
mod rules;
mod session;

pub(crate) const PLUGIN_NAME: &str = "members";
