//! The USB port a device is on, kept as its path (`docs/signals-and-synapses.md`, Device
//! identity). It tells two alike sticks without a serial apart, so it must be the same after a
//! restart (Alan and Krondor, 2026-12-25).

/// The path to keep for the device SDL has at `path`. On Windows SDL's own path names the port.
#[cfg(not(target_os = "linux"))]
pub(crate) fn path_of(path: String) -> String {
    path
}

/// The path to keep for the device SDL has at `path`: its USB port, such as
/// `usb-0000:2f:00.3-3.3.4/input0`, each socket of a hub one of its own.
///
/// WHY: Linux numbers `/dev/input/event8` in the order devices are found, so after a restart or a
/// replug the same stick can have another number, and another stick this one. A device that is not
/// on USB keeps SDL's path.
#[cfg(target_os = "linux")]
pub(crate) fn path_of(path: String) -> String {
    linux::port(std::path::Path::new("/sys/class"), &path).unwrap_or(path)
}

#[cfg(target_os = "linux")]
mod linux {
    use std::fs;
    use std::path::Path;

    /// The USB port of the device at `path`, read from the system's list of devices in `classes`.
    /// Only reads text the kernel keeps; the device itself is not opened.
    pub(super) fn port(classes: &Path, path: &str) -> Option<String> {
        let name = Path::new(path).file_name()?.to_str()?;
        if name.starts_with("hidraw") {
            let about = classes.join("hidraw").join(name).join("device/uevent");
            let about = fs::read_to_string(about).ok()?;
            let port = about
                .lines()
                .find_map(|line| line.strip_prefix("HID_PHYS="));
            return usb(port?);
        }
        let device = fs::canonicalize(classes.join("input").join(name).join("device")).ok()?;
        let port = usb(&fs::read_to_string(device.join("phys")).ok()?)?;
        Some(match place(&device)? {
            0 => port,
            place => format!("{port}#{}", place + 1),
        })
    }

    fn usb(port: &str) -> Option<String> {
        let port = port.trim();
        port.starts_with("usb-").then(|| port.to_owned())
    }

    /// How many devices the same plug has before the one at `device`: an adapter for two gamepads
    /// is two devices on one port.
    fn place(device: &Path) -> Option<usize> {
        let number = |name: &str| name.strip_prefix("input")?.parse::<u32>().ok();
        let own = number(device.file_name()?.to_str()?)?;
        let others = fs::read_dir(device.parent()?).ok()?;
        let others = others.filter_map(|other| number(other.ok()?.file_name().to_str()?));
        Some(others.filter(|&other| other < own).count())
    }

    #[cfg(test)]
    mod tests {
        use std::os::unix::fs::symlink;
        use std::path::PathBuf;

        use super::*;

        /// A made-up `/sys/class`, removed when dropped.
        struct Classes(PathBuf);

        impl Classes {
            fn new(name: &str) -> Classes {
                let name = format!("starvizion-usb-port-{name}-{}", std::process::id());
                let folder = std::env::temp_dir().join(name);
                fs::create_dir_all(folder.join("input")).unwrap();
                Classes(folder)
            }

            /// The device `input<input>` of `plug`, read as `event<event>`.
            fn device(&self, plug: &str, input: u32, event: u32, phys: &str) {
                let device = self.0.join(plug).join(format!("input{input}"));
                fs::create_dir_all(&device).unwrap();
                fs::write(device.join("phys"), format!("{phys}\n")).unwrap();
                let link = self.0.join("input").join(format!("event{event}"));
                fs::create_dir_all(&link).unwrap();
                symlink(device, link.join("device")).unwrap();
            }

            fn port(&self, path: &str) -> Option<String> {
                port(&self.0, path)
            }
        }

        impl Drop for Classes {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        #[test]
        fn a_stick_is_on_its_usb_port_whatever_its_number() {
            let hub = "usb-0000:2f:00.3-3.3.4/input0";
            for (start, event) in [("first", 8), ("second", 3)] {
                let classes = Classes::new(start);
                classes.device("plug", 20 + event, event, hub);
                let path = format!("/dev/input/event{event}");
                assert_eq!(classes.port(&path).as_deref(), Some(hub));
            }
        }

        #[test]
        fn two_gamepads_of_one_adapter_are_told_apart() {
            let classes = Classes::new("adapter");
            classes.device("plug", 9, 4, "usb-1/input0");
            classes.device("plug", 10, 5, "usb-1/input0");
            let ports = [4, 5].map(|event| classes.port(&format!("/dev/input/event{event}")));
            let ports = ports.map(Option::unwrap);
            assert_eq!(ports, ["usb-1/input0", "usb-1/input0#2"]);
        }

        #[test]
        fn a_device_read_as_hidraw_has_its_port_too() {
            let classes = Classes::new("hidraw");
            let device = classes.0.join("hidraw/hidraw3/device");
            fs::create_dir_all(&device).unwrap();
            let about = "HID_NAME=Pad\nHID_PHYS=usb-2/input0\nHID_UNIQ=\n";
            fs::write(device.join("uevent"), about).unwrap();
            let port = classes.port("/dev/hidraw3");
            assert_eq!(port.as_deref(), Some("usb-2/input0"));
        }

        #[test]
        fn a_device_that_is_not_on_usb_has_no_port() {
            let classes = Classes::new("bluetooth");
            classes.device("plug", 1, 1, "a4:c3:f0:00:00:01");
            assert_eq!(classes.port("/dev/input/event1"), None);
            assert_eq!(classes.port("/dev/input/event2"), None, "not listed");
        }
    }
}
