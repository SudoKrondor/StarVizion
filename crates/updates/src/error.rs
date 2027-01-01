//! Why there is no update. Each is worded for the user.

use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub enum UpdateError {
    /// No answer, or the connection broke off.
    Unreachable(String),
    /// GitHub answered with something else than what was asked for.
    Refused(String),
    /// More than a StarVizion can be.
    TooLarge,
    /// The download is not signed with StarVizion's key, or is another version or file than it says.
    NotOurs(String),
    /// The downloaded file could not be written or put in its place.
    NotWritten { path: PathBuf, error: io::Error },
    /// The setup could not be started.
    SetupNotStarted(io::Error),
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UpdateError::Unreachable(why) => write!(f, "GitHub could not be reached: {why}"),
            UpdateError::Refused(why) => write!(f, "GitHub did not give it: {why}"),
            UpdateError::TooLarge => write!(f, "The download is larger than StarVizion can be"),
            UpdateError::NotOurs(why) => write!(
                f,
                "The download was thrown away, as it is not the StarVizion it should be: {why}"
            ),
            UpdateError::NotWritten { path, error } => {
                write!(f, "{} could not be written: {error}", path.display())
            }
            UpdateError::SetupNotStarted(error) => {
                write!(f, "The setup could not be started: {error}")
            }
        }
    }
}

impl Error for UpdateError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            UpdateError::NotWritten { error, .. } | UpdateError::SetupNotStarted(error) => {
                Some(error)
            }
            _ => None,
        }
    }
}
