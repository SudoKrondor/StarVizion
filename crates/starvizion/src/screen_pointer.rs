//! Where the mouse pointer is on the whole screen, for dragging a Vizlet window that no window
//! manager moves (D52). Only X11 can say, XWayland included; elsewhere there is no such window
//! and [`ScreenPointer::connect`] always fails.
//!
//! WHY: winit gives the pointer only relative to the window. A window moved while the pointer
//! events are still on their way would add the same step twice and shake under the hand; the
//! screen position, asked for when an event arrives, is right however far the window has moved.

/// Where the pointer is on the screen, in physical pixels, and whether the left (primary) button
/// is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pointer {
    pub at: (i32, i32),
    pub left_held: bool,
}

/// A connection to the X11 display, of its own, for asking where the pointer is.
#[cfg(target_os = "linux")]
pub struct ScreenPointer {
    connection: x11rb::rust_connection::RustConnection,
    root: x11rb::protocol::xproto::Window,
}

#[cfg(target_os = "linux")]
impl ScreenPointer {
    pub fn connect() -> Result<ScreenPointer, String> {
        use x11rb::connection::Connection as _;
        let (connection, screen) =
            x11rb::connect(None).map_err(|error| format!("no X11 display: {error}"))?;
        let root = connection
            .setup()
            .roots
            .get(screen)
            .ok_or("the X11 display has no such screen")?
            .root;
        Ok(ScreenPointer { connection, root })
    }

    /// Where the pointer is now, and whether the left button is held.
    ///
    /// WHY: a round trip to the X server on the drawing thread, which the coding standard
    /// otherwise keeps off it. It is local and asked only while a window is dragged, and winit
    /// makes the same kind of round trip for every frame's window position.
    pub fn now(&self) -> Result<Pointer, String> {
        use x11rb::protocol::xproto::{ConnectionExt as _, KeyButMask};
        let reply = self
            .connection
            .query_pointer(self.root)
            .map_err(|error| format!("the pointer could not be asked for: {error}"))?
            .reply()
            .map_err(|error| format!("the X server did not say where the pointer is: {error}"))?;
        Ok(Pointer {
            at: (reply.root_x.into(), reply.root_y.into()),
            left_held: reply.mask.contains(KeyButMask::BUTTON1),
        })
    }
}

/// Whether an X11 display answers: XWayland on a Wayland desktop, or an X11 session.
#[cfg(target_os = "linux")]
pub fn x11_answers() -> bool {
    x11rb::connect(None).is_ok()
}

/// There is no X11 here, so there is never a screen pointer.
#[cfg(not(target_os = "linux"))]
pub enum ScreenPointer {}

#[cfg(not(target_os = "linux"))]
impl ScreenPointer {
    pub fn connect() -> Result<ScreenPointer, String> {
        Err("only X11 windows are dragged by StarVizion itself".to_owned())
    }

    pub fn now(&self) -> Result<Pointer, String> {
        match *self {}
    }
}
