//! Opens a page in the user's own browser.

use std::thread;

/// Opens the web page `address`, on a thread of its own, as a browser can take a moment to start. A failure is
/// logged.
pub fn open(address: &str) {
    let address = address.to_owned();
    let spawned = thread::Builder::new()
        .name("browser".to_owned())
        .spawn(move || {
            if let Err(error) = webbrowser::open(&address) {
                tracing::error!("your browser could not be opened: {error}");
            }
        });
    if let Err(error) = spawned {
        tracing::error!("your browser could not be opened: {error}");
    }
}
