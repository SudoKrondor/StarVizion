//! A device's USB serial from SDL's own list of HID devices, for the sticks SDL's joystick API
//! gives none for: on Windows it reads most sticks through DirectInput, which has no serial
//! (D43; `docs/signals-and-synapses.md`, Device identity).

#[cfg(windows)]
pub(crate) use windows::serial;

/// The serial of the device at `path`. Always `None` here: outside Windows SDL lists HID devices
/// under other paths than its joysticks, so the two cannot be matched.
#[cfg(not(windows))]
pub(crate) fn serial(_vendor_id: u16, _product_id: u16, _path: &str) -> Option<String> {
    None
}

#[cfg(windows)]
#[expect(unsafe_code, reason = "the SDL3 FFI calls of this lookup")]
mod windows {
    use std::ffi::CStr;
    use std::ptr::NonNull;

    use sdl3_sys::hidapi::{SDL_hid_device_info, SDL_hid_enumerate, SDL_hid_free_enumeration};

    /// The serial of the device at `path`; `None` if it has none or is not listed. Only lists
    /// devices: it neither reads from nor writes to one. Takes tens of milliseconds, so it is
    /// called on the input thread, once per added device.
    ///
    /// A device missing from the list is looked up once more, then logged: since Vizlets and
    /// device names hold serials, a stick read without its serial is not found by them.
    pub(crate) fn serial(vendor_id: u16, product_id: u16, path: &str) -> Option<String> {
        let mut missing = String::new();
        for _ in 0..2 {
            let devices = HidList::of(vendor_id, product_id);
            if let Some(device) = devices.iter().find(|device| is_at(device, path)) {
                return serial_of(device);
            }
            missing = if devices.iter().next().is_none() {
                "SDL's HID list was empty".to_owned()
            } else {
                "the device is not in SDL's HID list".to_owned()
            };
        }
        tracing::warn!(
            "no serial read for device {vendor_id:04x}:{product_id:04x}: {missing}; Vizlets \
             saved with its serial will not find it"
        );
        None
    }

    /// SDL's list of HID devices, freed when dropped.
    struct HidList(Option<NonNull<SDL_hid_device_info>>);

    impl HidList {
        fn of(vendor_id: u16, product_id: u16) -> HidList {
            // SAFETY: plain FFI call; SDL returns the head of a list the caller frees, or null.
            HidList(NonNull::new(unsafe {
                SDL_hid_enumerate(vendor_id, product_id)
            }))
        }

        fn iter(&self) -> impl Iterator<Item = &SDL_hid_device_info> {
            // SAFETY: the head and every `next` is null or an entry of this list, which lives
            // until `self` is dropped.
            let entry = |raw: NonNull<SDL_hid_device_info>| unsafe { raw.as_ref() };
            std::iter::successors(self.0.map(entry), move |device| {
                NonNull::new(device.next).map(entry)
            })
        }
    }

    impl Drop for HidList {
        fn drop(&mut self) {
            if let Some(head) = self.0 {
                // SAFETY: the list came from SDL_hid_enumerate and is freed only here.
                unsafe { SDL_hid_free_enumeration(head.as_ptr()) }
            }
        }
    }

    /// The same Windows device path, which SDL's two lists write in different case.
    fn is_at(device: &SDL_hid_device_info, path: &str) -> bool {
        if device.path.is_null() {
            return false;
        }
        // SAFETY: not null, and a NUL-terminated string owned by the list `device` is in.
        let listed = unsafe { CStr::from_ptr(device.path) };
        listed.to_bytes().eq_ignore_ascii_case(path.as_bytes())
    }

    fn serial_of(device: &SDL_hid_device_info) -> Option<String> {
        let start = NonNull::new(device.serial_number)?;
        // SAFETY: not null, and a wide string ending in 0: no unit past that 0 is read.
        let length = (0..).take_while(|&at| unsafe { *start.as_ptr().add(at) } != 0);
        let length = length.count();
        // SAFETY: the `length` units before the closing 0 were just read.
        let units = unsafe { std::slice::from_raw_parts(start.as_ptr(), length) };
        Some(String::from_utf16_lossy(units)).filter(|serial| !serial.is_empty())
    }
}
