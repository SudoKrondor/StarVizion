//! Why an installation was not counted.

use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CountError {
    /// No answer, or one that cannot be read.
    Unreachable(String),
    /// Firebase said no, with this HTTP status.
    Refused(u16),
}

impl fmt::Display for CountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CountError::Unreachable(why) => write!(f, "Firebase could not be reached: {why}"),
            CountError::Refused(status) => write!(f, "Firebase refused it with HTTP {status}"),
        }
    }
}

impl Error for CountError {}
