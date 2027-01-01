//! Looks for a newer StarVizion, downloads and checks it, and puts it in place of the one that runs (D114).
//!
//! [`Source`] is where releases come from, and [`Installed`] is how this StarVizion was installed. Every call here
//! waits for the network or the disk, so none belongs on the render thread. Nothing is asked of the user here, and
//! nothing is closed: the app does both.

#![forbid(unsafe_code)]

mod error;
mod installed;
mod source;

pub use error::UpdateError;
pub use installed::{Installed, Next};
pub use semver::Version;
pub use source::{Release, Source};

/// The version of the StarVizion that runs.
///
/// # Panics
///
/// Never: Cargo takes no other form of version.
pub fn this_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo checks the version it builds")
}
