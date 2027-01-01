//! Counts this installation of StarVizion (D119): its version, and whether it runs on Windows or Linux, under a random
//! id that names nobody. Nothing else is sent.
//!
//! The counts are in the Firebase project that counts Elite Intel's installations, in a collection of their own. Every
//! call here waits for the network, so none belongs on the render thread. When to count is up to the app.

#![forbid(unsafe_code)]

mod counter;
mod error;

pub use counter::{Counter, SignedIn};
pub use error::CountError;
