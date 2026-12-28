//! The main monitor's area without a taskbar or panel, where a new Vizlet opens (D90). winit knows
//! the monitors but not what is kept free on them, so each system is asked for that itself.

use eframe::egui::{Rect, pos2, vec2};
use egui_winit::winit::monitor::MonitorHandle;
use egui_winit::winit::window::Window;

/// The main monitor's free area in egui points, as `window` finds it now. `None` if there is no
/// monitor to be found.
pub fn free_area(window: &Window) -> Option<Rect> {
    // WHY: with no monitor set as the main one, X11 gives a made-up one of a single pixel.
    let is_real = |monitor: &MonitorHandle| monitor.size().width > 1;
    let primary = window.primary_monitor().filter(is_real);
    let monitor = primary.or_else(|| window.available_monitors().next())?;
    let (at, size) = (monitor.position(), monitor.size());
    let whole = Rect::from_min_size(
        pos2(at.x as f32, at.y as f32),
        vec2(size.width as f32, size.height as f32),
    );
    let free = work_area(&monitor)
        // WHY: the window then opens at the corner of the whole monitor, at worst partly over or
        // under a taskbar.
        .inspect_err(|reason| tracing::info!(%reason, "a taskbar is not taken into account"))
        .ok();
    Some(without_panels(whole, free) / monitor.scale_factor() as f32)
}

/// The part of the monitor `whole` that is in `free`, or all of it if that leaves nothing. Physical
/// pixels.
///
/// WHY: X11 gives one area for all the monitors together, which reaches past this one.
fn without_panels(whole: Rect, free: Option<Rect>) -> Rect {
    free.map(|free| whole.intersect(free))
        .filter(Rect::is_positive)
        .unwrap_or(whole)
}

/// The monitor's area without the taskbar, in physical pixels.
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "Windows says where the taskbar is not only through its own API"
)]
fn work_area(monitor: &MonitorHandle) -> Result<Rect, String> {
    use egui_winit::winit::platform::windows::MonitorHandleExtWindows as _;
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};

    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a MONITORINFO that lives through the call and says its own size, so Windows
    // writes only within it. A monitor that is gone by now is an invalid handle, for which the call
    // fails and writes nothing.
    let known = unsafe { GetMonitorInfoW(monitor.hmonitor() as HMONITOR, &mut info) };
    if known == 0 {
        return Err("Windows does not know the main monitor".to_owned());
    }
    let free = info.rcWork;
    Ok(Rect::from_min_max(
        pos2(free.left as f32, free.top as f32),
        pos2(free.right as f32, free.bottom as f32),
    ))
}

/// The area without panels as the window manager gives it: one for all monitors together, in physical
/// pixels.
///
/// WHY: a round trip to the X server on the drawing thread, as in `screen_pointer.rs`. It is local
/// and made once for each new Vizlet.
#[cfg(target_os = "linux")]
fn work_area(_: &MonitorHandle) -> Result<Rect, String> {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};

    let failed = |error: &dyn std::fmt::Display| format!("the X server did not say: {error}");
    let (connection, screen) = x11rb::connect(None).map_err(|error| failed(&error))?;
    let root = connection.setup().roots.get(screen);
    let root = root.ok_or("the X11 display has no such screen")?.root;
    let atom = connection
        .intern_atom(false, b"_NET_WORKAREA")
        .map_err(|error| failed(&error))?
        .reply()
        .map_err(|error| failed(&error))?
        .atom;
    // WHY: only the first four numbers, the first virtual desktop's. Panels are on all of them.
    let reply = connection
        .get_property(false, root, atom, AtomEnum::CARDINAL, 0, 4)
        .map_err(|error| failed(&error))?
        .reply()
        .map_err(|error| failed(&error))?;
    let numbers: Vec<u32> = reply.value32().into_iter().flatten().collect();
    let &[x, y, width, height] = numbers.as_slice() else {
        return Err("the window manager does not say where its panels are not".to_owned());
    };
    Ok(Rect::from_min_size(
        pos2(x as f32, y as f32),
        vec2(width as f32, height as f32),
    ))
}

#[cfg(not(any(windows, target_os = "linux")))]
fn work_area(_: &MonitorHandle) -> Result<Rect, String> {
    Err("it is not known on this system".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
        Rect::from_min_max(pos2(left, top), pos2(right, bottom))
    }

    #[test]
    fn a_taskbar_at_any_edge_is_left_out() {
        let whole = area(0.0, 0.0, 1920.0, 1080.0);
        for free in [
            area(0.0, 48.0, 1920.0, 1080.0),
            area(0.0, 0.0, 1860.0, 1080.0),
            area(0.0, 0.0, 1920.0, 1032.0),
        ] {
            assert_eq!(without_panels(whole, Some(free)), free);
        }
    }

    #[test]
    fn an_area_of_all_monitors_together_is_cut_to_the_main_one() {
        let main = area(1920.0, 0.0, 4480.0, 1440.0);
        let of_all = area(0.0, 32.0, 6400.0, 1440.0);

        let free = without_panels(main, Some(of_all));

        assert_eq!(free, area(1920.0, 32.0, 4480.0, 1440.0));
    }

    #[test]
    fn with_no_area_or_one_beside_the_monitor_it_is_the_whole_monitor() {
        let whole = area(0.0, 0.0, 1920.0, 1080.0);
        assert_eq!(without_panels(whole, None), whole);
        let beside = area(1920.0, 0.0, 3840.0, 1080.0);
        assert_eq!(without_panels(whole, Some(beside)), whole);
    }
}
