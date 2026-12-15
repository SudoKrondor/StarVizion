//! TEMPORARY: the click-through experiment (Alan, 2026-12-14). Delete this file, its uses in
//! `vizlet_windows.rs` and `window_panel.rs`, the `windows-sys` dependency, and put
//! `#![forbid(unsafe_code)]` back in `main.rs` once a method is chosen (`docs/vr-overlay.md`).
//!
//! With winit's mouse passthrough the window becomes `WS_EX_TRANSPARENT | WS_EX_LAYERED`, and on
//! Windows it stops showing new frames. Each method here is a way to try, picked per Vizlet in
//! the Vizlet Window tab while StarVizion runs. Nothing is saved.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use starvizion_model::VizletId;

/// How a click-through window lets the mouse pass.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Method {
    /// winit's mouse passthrough, as built in slice 4: freezes on Windows.
    #[default]
    Winit,
    /// winit's passthrough, then the layered window told to show the window at full opacity
    /// (`SetLayeredWindowAttributes`, `LWA_ALPHA` 255).
    WinitLayeredAlpha,
    /// No winit passthrough: only `WS_EX_TRANSPARENT` set by StarVizion, `WS_EX_LAYERED` left
    /// off. It may draw but not let clicks through; that is what the test shows.
    TransparentOnly,
    /// Method 2, and each frame the window is made to paint now (`RedrawWindow` with
    /// `RDW_UPDATENOW`): a `WS_EX_TRANSPARENT` window is otherwise painted only after the windows
    /// beneath it, so eframe, which draws on `WM_PAINT`, gets a frame only now and then.
    LayeredAlphaPaintNow,
    /// Method 3, made to paint now each frame.
    TransparentPaintNow,
}

impl Method {
    pub const ALL: [Method; 5] = [
        Method::Winit,
        Method::WinitLayeredAlpha,
        Method::TransparentOnly,
        Method::LayeredAlphaPaintNow,
        Method::TransparentPaintNow,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Method::Winit => "1. winit passthrough (as now)",
            Method::WinitLayeredAlpha => "2. winit + layered alpha 255",
            Method::TransparentOnly => "3. transparent style only",
            Method::LayeredAlphaPaintNow => "4. method 2 + paint now",
            Method::TransparentPaintNow => "5. method 3 + paint now",
        }
    }

    /// Whether winit's own mouse passthrough is switched on.
    pub fn winit_passthrough(self, click_through: bool) -> bool {
        click_through && !matches!(self, Method::TransparentOnly | Method::TransparentPaintNow)
    }
}

// WHY: a throwaway switch, read by the window code and set by the Vizlet Window tab; a global keeps
// the experiment out of every signature between them, so deleting it touches two lines.
static METHODS: LazyLock<Mutex<HashMap<VizletId, Method>>> = LazyLock::new(Mutex::default);

pub fn method(id: VizletId) -> Method {
    let methods = METHODS.lock().unwrap_or_else(PoisonError::into_inner);
    methods.get(&id).copied().unwrap_or_default()
}

pub fn set_method(id: VizletId, method: Method) {
    let mut methods = METHODS.lock().unwrap_or_else(PoisonError::into_inner);
    methods.insert(id, method);
}

/// Puts the window titled `title` in the state `method` needs. Called every frame; changes
/// nothing when the window is already so, and does nothing for winit's own method.
#[cfg(windows)]
pub fn apply(title: &str, method: Method, click_through: bool) {
    windows::apply(title, method, click_through);
}

#[cfg(not(windows))]
pub fn apply(_title: &str, _method: Method, _click_through: bool) {}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the Win32 calls of the click-through experiment"
)]
mod windows {
    use std::ptr;

    use windows_sys::Win32::Graphics::Gdi::{RDW_INTERNALPAINT, RDW_UPDATENOW, RedrawWindow};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GWL_EXSTYLE, GetLayeredWindowAttributes, GetWindowLongPtrW, LWA_ALPHA,
        SetLayeredWindowAttributes, SetWindowLongPtrW, WS_EX_LAYERED, WS_EX_TRANSPARENT,
    };

    use super::Method;

    pub(super) fn apply(title: &str, method: Method, click_through: bool) {
        if method == Method::Winit {
            return;
        }
        let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
        // SAFETY: no class name, and a NUL-terminated title that lives through the call.
        let window = unsafe { FindWindowW(ptr::null(), title.as_ptr()) };
        if window.is_null() {
            return;
        }
        // SAFETY: a window handle FindWindowW just returned; reading a style changes nothing.
        let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) };
        let (transparent, layered) = (WS_EX_TRANSPARENT as isize, WS_EX_LAYERED as isize);
        let paint_now = matches!(
            method,
            Method::LayeredAlphaPaintNow | Method::TransparentPaintNow
        );
        match method {
            Method::Winit => {}
            Method::WinitLayeredAlpha | Method::LayeredAlphaPaintNow => {
                if !click_through || style & layered == 0 {
                    return;
                }
                let (mut alpha, mut flags) = (0u8, 0u32);
                // SAFETY: the window is valid, the key may be null, and both out-pointers point
                // at locals.
                let read = unsafe {
                    GetLayeredWindowAttributes(window, ptr::null_mut(), &mut alpha, &mut flags)
                };
                if read == 0 || flags & LWA_ALPHA == 0 || alpha != 255 {
                    // SAFETY: the window is valid and layered; full opacity, no colour key.
                    unsafe { SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA) };
                }
            }
            Method::TransparentOnly | Method::TransparentPaintNow => {
                let wanted = if click_through {
                    (style | transparent) & !layered
                } else {
                    style & !transparent
                };
                if wanted != style {
                    // SAFETY: the window is valid; only its extended style is changed.
                    unsafe { SetWindowLongPtrW(window, GWL_EXSTYLE, wanted) };
                }
            }
        }
        if paint_now && click_through {
            // SAFETY: the window is valid, the whole window is meant (no rectangle, no region).
            unsafe {
                RedrawWindow(
                    window,
                    ptr::null(),
                    ptr::null_mut(),
                    RDW_INTERNALPAINT | RDW_UPDATENOW,
                )
            };
        }
    }
}
