//! Reads every attached controller and publishes each change as a numbered Signal: a button (on or
//! off) or an axis (−1.0 to 1.0), with no meaning attached (`docs/signals-and-synapses.md`).
//!
//! [`InputThread::start`] runs the reading on a thread of its own, never the render thread. Each
//! device is identified by its [`DeviceIdentity`](starvizion_model::DeviceIdentity) and reported
//! when it is added or removed. Nothing above this crate knows that SDL3 does the reading (D13,
//! D20). StarVizion only reads: no device is opened exclusively and nothing is sent to one.

#![deny(unsafe_code)]

mod device_state;
mod hid_serial;
#[expect(unsafe_code, reason = "the SDL3 FFI calls live here and in hid_serial")]
mod sdl;
mod signal;
mod unread;
mod usb_port;

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryIter};
use std::thread::{self, JoinHandle};

pub use signal::{DeviceInfo, DeviceKey, InputEvent, SignalId, SignalValue};
pub use unread::UnreadController;
// WHY: the type lives in `model` so a Vizlet file can store it (D25); re-exported so callers of
// this crate need not know that.
pub use starvizion_model::SignalKind;

/// The input thread. Dropping it stops the thread and waits for it (at most a tenth of a second).
pub struct InputThread {
    events: Receiver<InputEvent>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl InputThread {
    /// Starts reading. Every device already attached arrives first as
    /// [`InputEvent::DeviceAdded`]. `wake` is called on the input thread after each batch of
    /// events, so the app can repaint without polling; it must return quickly.
    ///
    /// # Errors
    ///
    /// [`InputError::Sdl`] if SDL's joystick subsystem does not start, and the thread errors if
    /// the input thread cannot be started.
    pub fn start(wake: impl Fn() + Send + 'static) -> Result<InputThread, InputError> {
        let (event_sender, events) = mpsc::channel();
        let (started_sender, started) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let publisher = sdl::Publisher {
            events: event_sender,
            wake: Box::new(wake),
        };
        let thread_stop = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("input".to_owned())
            .spawn(move || sdl::run(started_sender, publisher, &thread_stop))
            .map_err(InputError::ThreadSpawn)?;
        started.recv().map_err(|_| InputError::ThreadStopped)??;
        Ok(InputThread {
            events,
            stop,
            thread: Some(thread),
        })
    }

    /// Every event published since the last call, oldest first. Never blocks.
    pub fn events(&self) -> TryIter<'_, InputEvent> {
        self.events.try_iter()
    }
}

impl Drop for InputThread {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let Some(thread) = self.thread.take() else {
            return;
        };
        if thread.join().is_err() {
            tracing::error!("the input thread panicked");
        }
    }
}

/// Why input could not start.
#[derive(Debug)]
pub enum InputError {
    /// SDL's joystick subsystem did not start; SDL's own message.
    Sdl(String),
    /// The operating system would not start the input thread.
    ThreadSpawn(std::io::Error),
    /// The input thread ended before it reported whether SDL started.
    ThreadStopped,
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputError::Sdl(message) => write!(f, "controller input could not start: {message}"),
            InputError::ThreadSpawn(error) => {
                write!(f, "the input thread could not start: {error}")
            }
            InputError::ThreadStopped => write!(f, "the input thread stopped while starting"),
        }
    }
}

impl std::error::Error for InputError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            InputError::ThreadSpawn(error) => Some(error),
            InputError::Sdl(_) | InputError::ThreadStopped => None,
        }
    }
}
