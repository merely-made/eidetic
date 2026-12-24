//! Finds the outside standards tests that a repository runs, and reads and writes their counts.
//!
//! The tests are in the [paredros](https://github.com/merely-made/paredros) repository, cloned
//! beside the repository that runs them. `PAREDROS_DIR` names another copy.
//!
//! ```no_run
//! let rdf = paredros::suite!("rdf-tests");
//! println!("{} at {}", rdf.folder().display(), rdf.commit());
//! ```

mod git;
mod list;
pub mod results;
mod suite;

pub use list::{Kept, Listed};
pub use suite::{Suite, Suites};

use std::fmt;

/// The variable that names another copy of paredros.
pub const DIR_VARIABLE: &str = "PAREDROS_DIR";
/// Where a missing copy comes from.
pub const REPOSITORY: &str = "https://github.com/merely-made/paredros.git";
/// The list of suites, at the top of paredros.
pub const LIST: &str = "suites.toml";

/// What went wrong, with the command that fixes it where there is one.
#[derive(Clone, PartialEq, Eq)]
pub struct Error(pub String);

/// The message as it is, so that a test's `unwrap` shows the command on its own line.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// The [`Suite`] at a path of the list, for a test in the crate that calls this.
///
/// # Panics
///
/// If the suite is not here, with the command that gets it.
#[macro_export]
macro_rules! suite {
    ($path:expr) => {
        $crate::Suites::beside(env!("CARGO_MANIFEST_DIR"))
            .and_then(|suites| suites.suite($path))
            .unwrap()
    };
}

/// The operating system, as a results row names it.
#[must_use]
pub fn system() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Windows",
        "linux" => "Linux",
        "macos" => "macOS",
        other => other,
    }
}

/// The graphics that a program drew with, as a results row names them, from what the program itself
/// reports: "Vulkan, AMD Radeon Graphics (RADV RENOIR), Mesa 26.3.2".
#[must_use]
pub fn graphics(backend: &str, adapter: &str, driver: &str) -> String {
    let parts = [backend, adapter, driver].map(str::trim);
    let named: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    named.join(", ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn graphics_leaves_out_what_is_not_reported() {
        let radeon = "AMD Radeon Graphics (RADV RENOIR)";
        let full = super::graphics("Vulkan", radeon, "Mesa 26.3.2");
        assert_eq!(
            full,
            "Vulkan, AMD Radeon Graphics (RADV RENOIR), Mesa 26.3.2"
        );
        assert_eq!(super::graphics("Metal", "Apple M4", " "), "Metal, Apple M4");
    }
}
