//! Script resolver re-export for the `filechooser` module.

pub use crate::resolver::resolve_script;

#[cfg(test)]
use crate::error::AppError;
#[cfg(test)]
use std::fs;
#[cfg(test)]
use std::path::Path;
#[cfg(test)]
use xdg_desktop_portal_gigas_core::CoreError;

#[cfg(test)]
mod tests;
