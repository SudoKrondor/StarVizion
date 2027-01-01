//! The SDL3 backend: reads every controller through SDL's joystick API (never its gamepad API, D20)
//! on the input thread, and publishes changes. Every SDL call and pointer stays in this module and
//! `hid_serial`, and on that thread.

use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_int};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use sdl3_sys::error::SDL_GetError;
use sdl3_sys::events::{
    SDL_EVENT_JOYSTICK_ADDED, SDL_EVENT_JOYSTICK_AXIS_MOTION, SDL_EVENT_JOYSTICK_BUTTON_DOWN,
    SDL_EVENT_JOYSTICK_BUTTON_UP, SDL_EVENT_JOYSTICK_HAT_MOTION, SDL_EVENT_JOYSTICK_REMOVED,
    SDL_Event, SDL_EventType, SDL_PollEvent, SDL_WaitEventTimeout,
};
use sdl3_sys::hints::{
    SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, SDL_HINT_NO_SIGNAL_HANDLERS, SDL_SetHint,
};
use sdl3_sys::init::{SDL_INIT_JOYSTICK, SDL_InitSubSystem, SDL_Quit, SDL_QuitSubSystem};
use sdl3_sys::joystick::{
    SDL_CloseJoystick, SDL_GetJoystickAxis, SDL_GetJoystickButton, SDL_GetJoystickHat,
    SDL_GetJoystickName, SDL_GetJoystickPath, SDL_GetJoystickProduct, SDL_GetJoystickSerial,
    SDL_GetJoystickVendor, SDL_GetNumJoystickAxes, SDL_GetNumJoystickButtons,
    SDL_GetNumJoystickHats, SDL_Joystick, SDL_JoystickID, SDL_OpenJoystick, SDL_UpdateJoysticks,
};
use starvizion_model::DeviceIdentity;
use tracing::{debug, info, warn};

use crate::device_state::{DeviceState, RawState};
use crate::signal::{DeviceInfo, DeviceKey, InputEvent};
use crate::unread::Lookout;
use crate::{InputError, hid_serial, usb_port};

/// How long the thread waits for an SDL event before checking whether it was asked to stop.
const WAIT_TIMEOUT_MS: i32 = 100;

/// Where the input thread sends its events, and how it tells the app to look at them.
pub(crate) struct Publisher {
    pub events: Sender<InputEvent>,
    pub wake: Box<dyn Fn() + Send>,
}

impl Publisher {
    /// `false` once the receiving side has gone, which means the app no longer listens.
    fn send(&self, event: InputEvent) -> bool {
        self.events.send(event).is_ok()
    }
}

/// The input thread's body. Reports through `started` whether SDL came up, then publishes until
/// `stop` is set or nobody listens any more.
pub(crate) fn run(
    started: Sender<Result<(), InputError>>,
    publisher: Publisher,
    stop: &AtomicBool,
) {
    let subsystem = match JoystickSubsystem::init() {
        Ok(subsystem) => subsystem,
        Err(error) => {
            // WHY: start() waits on this channel; if it has gone, nobody is left to tell.
            let _ = started.send(Err(error));
            return;
        }
    };
    if started.send(Ok(())).is_err() {
        return;
    }
    let mut devices = HashMap::new();
    let mut lookout = Lookout::default();
    while !stop.load(Ordering::Relaxed) {
        if let Some(unread) = lookout.news() {
            if !publisher.send(InputEvent::UnreadControllers(unread)) {
                return;
            }
            (publisher.wake)();
        }
        let Some(first) = subsystem.wait_event(WAIT_TIMEOUT_MS) else {
            continue;
        };
        let Some(published) = handle_batch(first, &subsystem, &mut devices, &publisher) else {
            debug!("input events have no receiver any more; input thread stops");
            return;
        };
        if published {
            (publisher.wake)();
        }
    }
}

/// Handles `first` and every event already queued behind it, so the app is woken once per batch.
/// `Some(true)` if anything was published, `None` if nobody listens any more.
fn handle_batch(
    first: SDL_Event,
    subsystem: &JoystickSubsystem,
    devices: &mut HashMap<DeviceKey, OpenDevice>,
    publisher: &Publisher,
) -> Option<bool> {
    let mut published = false;
    let mut next = Some(first);
    while let Some(event) = next {
        for input_event in handle(decode(&event), devices) {
            if !publisher.send(input_event) {
                return None;
            }
            published = true;
        }
        next = subsystem.poll_event();
    }
    Some(published)
}

struct OpenDevice {
    // WHY: never read, but owning it keeps the device open until it is removed.
    _joystick: Joystick,
    state: DeviceState,
}

fn handle(event: JoystickEvent, devices: &mut HashMap<DeviceKey, OpenDevice>) -> Vec<InputEvent> {
    match event {
        JoystickEvent::Added(id) => open_device(id, devices).into_iter().collect(),
        JoystickEvent::Removed(id) => {
            let key = device_key(id);
            if devices.remove(&key).is_none() {
                return Vec::new();
            }
            info!(?key, "device removed");
            vec![InputEvent::DeviceRemoved(key)]
        }
        JoystickEvent::Axis { id, index, value } => changed(devices, id, |state| {
            state.set_axis(index.into(), value).into_iter().collect()
        }),
        JoystickEvent::Button { id, index, down } => changed(devices, id, |state| {
            state.set_button(index.into(), down).into_iter().collect()
        }),
        JoystickEvent::Hat { id, index, value } => changed(devices, id, |state| {
            state
                .set_hat(index.into(), value)
                .into_iter()
                .flatten()
                .collect()
        }),
        JoystickEvent::Other => Vec::new(),
    }
}

fn changed(
    devices: &mut HashMap<DeviceKey, OpenDevice>,
    id: SDL_JoystickID,
    apply: impl FnOnce(&mut DeviceState) -> Vec<InputEvent>,
) -> Vec<InputEvent> {
    match devices.get_mut(&device_key(id)) {
        Some(device) => apply(&mut device.state),
        // WHY: a device that failed to open (already logged) still sends SDL events; skip them.
        None => Vec::new(),
    }
}

fn open_device(
    id: SDL_JoystickID,
    devices: &mut HashMap<DeviceKey, OpenDevice>,
) -> Option<InputEvent> {
    let joystick = match Joystick::open(id) {
        Ok(joystick) => joystick,
        Err(error) => {
            // WHY: one device SDL cannot open must not stop the others from being read.
            warn!(%error, "could not open a device");
            return None;
        }
    };
    let key = device_key(id);
    let raw = joystick.raw_state();
    let state = DeviceState::new(key, &raw);
    let info = DeviceInfo {
        key,
        name: joystick.name(),
        identity: joystick.identity(),
        axes: state.axes().to_vec(),
        buttons: state.buttons().to_vec(),
    };
    info!(
        ?key,
        name = %info.name,
        vendor_id = format_args!("{:04x}", info.identity.vendor_id()),
        product_id = format_args!("{:04x}", info.identity.product_id()),
        serial = info.identity.serial().unwrap_or("none"),
        path = info.identity.path(),
        axes = raw.axes.len(),
        buttons = raw.buttons.len(),
        hats = raw.hats.len(),
        "device added"
    );
    devices.insert(
        key,
        OpenDevice {
            _joystick: joystick,
            state,
        },
    );
    Some(InputEvent::DeviceAdded(info))
}

fn device_key(id: SDL_JoystickID) -> DeviceKey {
    DeviceKey::new(id.0)
}

/// The SDL events this backend acts on, read out of SDL's event union.
enum JoystickEvent {
    Added(SDL_JoystickID),
    Removed(SDL_JoystickID),
    Axis {
        id: SDL_JoystickID,
        index: u8,
        value: i16,
    },
    Button {
        id: SDL_JoystickID,
        index: u8,
        down: bool,
    },
    Hat {
        id: SDL_JoystickID,
        index: u8,
        value: u8,
    },
    Other,
}

fn decode(event: &SDL_Event) -> JoystickEvent {
    // SAFETY: every SDL event starts with its `type` field, whatever its kind.
    let kind = SDL_EventType(unsafe { event.r#type });
    // SAFETY (each arm): SDL fills the union member that matches the event's type.
    match kind {
        SDL_EVENT_JOYSTICK_ADDED => JoystickEvent::Added(unsafe { event.jdevice }.which),
        SDL_EVENT_JOYSTICK_REMOVED => JoystickEvent::Removed(unsafe { event.jdevice }.which),
        SDL_EVENT_JOYSTICK_AXIS_MOTION => {
            let axis = unsafe { event.jaxis };
            JoystickEvent::Axis {
                id: axis.which,
                index: axis.axis,
                value: axis.value,
            }
        }
        SDL_EVENT_JOYSTICK_BUTTON_DOWN | SDL_EVENT_JOYSTICK_BUTTON_UP => {
            let button = unsafe { event.jbutton };
            JoystickEvent::Button {
                id: button.which,
                index: button.button,
                down: button.down,
            }
        }
        SDL_EVENT_JOYSTICK_HAT_MOTION => {
            let hat = unsafe { event.jhat };
            JoystickEvent::Hat {
                id: hat.which,
                index: hat.hat,
                value: hat.value,
            }
        }
        _ => JoystickEvent::Other,
    }
}

/// SDL with its joystick subsystem running. Created and dropped on the input thread.
struct JoystickSubsystem;

impl JoystickSubsystem {
    fn init() -> Result<JoystickSubsystem, InputError> {
        // WHY: keep reading while a game has focus, which is the whole point of an overlay.
        set_hint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS);
        // WHY: SDL would otherwise take over Ctrl+C and SIGTERM, and the app would not stop.
        set_hint(SDL_HINT_NO_SIGNAL_HANDLERS);
        // SAFETY: plain FFI call; SDL reports failure through its return value.
        if !unsafe { SDL_InitSubSystem(SDL_INIT_JOYSTICK) } {
            return Err(InputError::Sdl(last_error()));
        }
        Ok(JoystickSubsystem)
    }

    fn wait_event(&self, timeout_ms: i32) -> Option<SDL_Event> {
        let mut event = SDL_Event::default();
        // SAFETY: `event` is a valid, writable SDL_Event.
        unsafe { SDL_WaitEventTimeout(&mut event, timeout_ms) }.then_some(event)
    }

    fn poll_event(&self) -> Option<SDL_Event> {
        let mut event = SDL_Event::default();
        // SAFETY: `event` is a valid, writable SDL_Event.
        unsafe { SDL_PollEvent(&mut event) }.then_some(event)
    }
}

impl Drop for JoystickSubsystem {
    fn drop(&mut self) {
        // SAFETY: SDL was started in `init`; every Joystick is dropped before this (they live in a
        // map local to `run`, declared after the subsystem).
        unsafe {
            SDL_QuitSubSystem(SDL_INIT_JOYSTICK);
            SDL_Quit();
        }
    }
}

/// Turns an SDL hint on. Called before SDL starts. A hint SDL refuses is logged; reading goes on.
fn set_hint(name: *const c_char) {
    // SAFETY: `name` is one of SDL's hint constants, and the value a NUL-terminated string.
    if !unsafe { SDL_SetHint(name, c"1".as_ptr()) } {
        warn!(error = %last_error(), "SDL refused a hint");
    }
}

/// An open SDL joystick, closed when dropped.
struct Joystick(NonNull<SDL_Joystick>);

impl Joystick {
    fn open(id: SDL_JoystickID) -> Result<Joystick, String> {
        // SAFETY: plain FFI call; SDL returns null for an id it does not know.
        let raw = unsafe { SDL_OpenJoystick(id) };
        NonNull::new(raw).map(Joystick).ok_or_else(last_error)
    }

    fn name(&self) -> String {
        // SAFETY: the joystick is open; SDL returns a string it owns, or null.
        unsafe { sdl_string(SDL_GetJoystickName(self.0.as_ptr())) }.unwrap_or_default()
    }

    fn identity(&self) -> DeviceIdentity {
        let joystick = self.0.as_ptr();
        // SAFETY: the joystick is open; the strings are owned by SDL, or null, and copied at once.
        let (vendor, product, serial, path) = unsafe {
            (
                SDL_GetJoystickVendor(joystick),
                SDL_GetJoystickProduct(joystick),
                sdl_string(SDL_GetJoystickSerial(joystick)),
                sdl_string(SDL_GetJoystickPath(joystick)),
            )
        };
        let path = path.unwrap_or_default();
        let serial = serial.or_else(|| hid_serial::serial(vendor, product, &path));
        let path = usb_port::path_of(path);
        DeviceIdentity::new(vendor, product, serial.as_deref(), &path)
    }

    fn raw_state(&self) -> RawState {
        // WHY: a just-opened device reads −1.0 on every axis until SDL has polled it once (seen on
        // a Thrustmaster T.16000M, 2026-12-04), so poll before reading the starting values.
        // SAFETY: plain FFI call on the thread that started SDL.
        unsafe { SDL_UpdateJoysticks() };
        let joystick = self.0.as_ptr();
        // SAFETY: the joystick is open, and every index is below the count SDL reported for it.
        unsafe {
            RawState {
                axes: (0..count(SDL_GetNumJoystickAxes(joystick)))
                    .map(|index| SDL_GetJoystickAxis(joystick, index))
                    .collect(),
                buttons: (0..count(SDL_GetNumJoystickButtons(joystick)))
                    .map(|index| SDL_GetJoystickButton(joystick, index))
                    .collect(),
                hats: (0..count(SDL_GetNumJoystickHats(joystick)))
                    .map(|index| SDL_GetJoystickHat(joystick, index))
                    .collect(),
            }
        }
    }
}

impl Drop for Joystick {
    fn drop(&mut self) {
        // SAFETY: opened by `open` and closed only here.
        unsafe { SDL_CloseJoystick(self.0.as_ptr()) }
    }
}

/// SDL reports −1 for a count it could not read; that is no inputs.
fn count(reported: c_int) -> c_int {
    reported.max(0)
}

/// Copies a string SDL owns. `None` for null.
///
/// # Safety
///
/// `text` is null or points to a NUL-terminated string that stays valid during the call.
unsafe fn sdl_string(text: *const c_char) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: not null, and the caller guarantees a valid NUL-terminated string.
    Some(
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned(),
    )
}

fn last_error() -> String {
    // SAFETY: SDL_GetError always returns a valid NUL-terminated string (empty if no error).
    unsafe { sdl_string(SDL_GetError()) }.unwrap_or_default()
}
