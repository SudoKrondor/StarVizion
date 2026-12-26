//! Which physical device a Signal comes from, as a Vizlet stores it so it finds the device again
//! after a restart or a replug.

use serde::{Deserialize, Serialize};

/// A device's identity: vendor ID, product ID and serial number, with the device path as the
/// tie-break when the serial is missing or two devices share one
/// (`docs/vizlet-and-node-system.md`, Multi-Device Identity).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "StoredDeviceIdentity")]
pub struct DeviceIdentity {
    vendor_id: u16,
    product_id: u16,
    serial: Option<String>,
    path: String,
}

impl DeviceIdentity {
    /// An empty serial counts as no serial: some devices report `""` rather than nothing.
    pub fn new(
        vendor_id: u16,
        product_id: u16,
        serial: Option<&str>,
        path: &str,
    ) -> DeviceIdentity {
        DeviceIdentity {
            vendor_id,
            product_id,
            serial: serial
                .filter(|serial| !serial.is_empty())
                .map(str::to_owned),
            path: path.to_owned(),
        }
    }

    pub fn vendor_id(&self) -> u16 {
        self.vendor_id
    }

    pub fn product_id(&self) -> u16 {
        self.product_id
    }

    pub fn serial(&self) -> Option<&str> {
        self.serial.as_deref()
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    /// The index of the connected device this stored identity refers to, if any.
    ///
    /// It must be one this identity [`matches`](DeviceIdentity::matches). A serial keeps a device
    /// recognised on another USB port. Only when that leaves more than one device (identical
    /// devices with no serial, or the same serial) does the path decide.
    pub fn find_in(&self, connected: &[DeviceIdentity]) -> Option<usize> {
        let mut same_device = connected
            .iter()
            .enumerate()
            .filter(|(_, candidate)| self.matches(candidate));
        let first = same_device.next()?;
        if same_device.next().is_none() {
            return Some(first.0);
        }
        connected
            .iter()
            .position(|candidate| self.matches(candidate) && candidate.path == self.path)
    }

    /// Whether `device` can be the one this stored identity refers to: the same vendor, product
    /// and serial. An identity stored without a serial also matches a device with one, since
    /// serials were not read on Windows before 2026-12-13 (D43).
    pub fn matches(&self, device: &DeviceIdentity) -> bool {
        device.vendor_id == self.vendor_id
            && device.product_id == self.product_id
            && (self.serial.is_none() || device.serial == self.serial)
    }

    /// Whether `other` is surely this very device: the same serial, or the same port where one of
    /// them has none.
    pub fn is_same_device(&self, other: &DeviceIdentity) -> bool {
        let same_model = other.vendor_id == self.vendor_id && other.product_id == self.product_id;
        same_model
            && match (&self.serial, &other.serial) {
                (Some(serial), Some(other)) => serial == other,
                _ => other.path == self.path,
            }
    }

    /// Whether this device and one of `others` can only be told apart by the port each is on:
    /// the same model, and no serial here (Alan, 2026-12-25). Then a device on another port is
    /// never taken for this one.
    pub fn needs_its_port(&self, others: &[DeviceIdentity]) -> bool {
        self.serial.is_none()
            && others
                .iter()
                .any(|other| self.matches(other) && other.path != self.path)
    }

    /// Whether this identity was stored without the serial `device` has, and is surely that very
    /// device: it also sits on the same path. On another path it may be a second stick of the
    /// same model, so nothing is taken over for good.
    pub fn lacks_serial_of(&self, device: &DeviceIdentity) -> bool {
        self.serial.is_none()
            && device.serial.is_some()
            && self.matches(device)
            && device.path == self.path
    }
}

/// A device identity as a file holds it, read through [`DeviceIdentity::new`] so an empty serial
/// still counts as no serial.
#[derive(Deserialize)]
struct StoredDeviceIdentity {
    vendor_id: u16,
    product_id: u16,
    serial: Option<String>,
    path: String,
}

impl From<StoredDeviceIdentity> for DeviceIdentity {
    fn from(stored: StoredDeviceIdentity) -> DeviceIdentity {
        DeviceIdentity::new(
            stored.vendor_id,
            stored.product_id,
            stored.serial.as_deref(),
            &stored.path,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VKB: (u16, u16) = (0x231d, 0x0200);

    fn stick(serial: Option<&str>, path: &str) -> DeviceIdentity {
        DeviceIdentity::new(VKB.0, VKB.1, serial, path)
    }

    #[test]
    fn an_empty_serial_is_no_serial() {
        assert_eq!(stick(Some(""), "/dev/input/event5").serial(), None);
    }

    #[test]
    fn an_empty_serial_in_a_file_loads_as_no_serial() {
        let stored = StoredDeviceIdentity {
            vendor_id: VKB.0,
            product_id: VKB.1,
            serial: Some(String::new()),
            path: "/dev/input/event5".to_owned(),
        };
        assert_eq!(DeviceIdentity::from(stored).serial(), None);
    }

    #[test]
    fn a_device_with_a_serial_is_found_on_another_port() {
        let stored = stick(Some("A1"), "/dev/input/event5");
        let connected = [
            stick(Some("B2"), "/dev/input/event5"),
            stick(Some("A1"), "/dev/input/event9"),
        ];
        assert_eq!(stored.find_in(&connected), Some(1));
    }

    #[test]
    fn two_identical_devices_without_serial_are_told_apart_by_path() {
        let left = stick(None, "/dev/input/event5");
        let right = stick(None, "/dev/input/event6");
        let connected = [right.clone(), left.clone()];
        assert_eq!(left.find_in(&connected), Some(1));
        assert_eq!(right.find_in(&connected), Some(0));
    }

    #[test]
    fn two_devices_sharing_a_serial_are_told_apart_by_path() {
        let stored = stick(Some("SAME"), "/dev/input/event6");
        let connected = [
            stick(Some("SAME"), "/dev/input/event5"),
            stick(Some("SAME"), "/dev/input/event6"),
        ];
        assert_eq!(stored.find_in(&connected), Some(1));
    }

    #[test]
    fn a_lone_device_without_serial_is_found_on_another_port() {
        let stored = stick(None, "/dev/input/event5");
        assert_eq!(stored.find_in(&[stick(None, "/dev/input/event9")]), Some(0));
    }

    #[test]
    fn identical_devices_without_serial_on_new_ports_are_not_guessed() {
        let stored = stick(None, "/dev/input/event5");
        let connected = [
            stick(None, "/dev/input/event8"),
            stick(None, "/dev/input/event9"),
        ];
        assert_eq!(stored.find_in(&connected), None);
    }

    #[test]
    fn an_identity_stored_without_a_serial_finds_the_device_that_now_has_one() {
        let stored = stick(None, "/dev/input/event5");
        let left = stick(Some("A1"), "/dev/input/event5");
        let right = stick(Some("B2"), "/dev/input/event6");
        assert_eq!(stored.find_in(std::slice::from_ref(&right)), Some(0));
        assert_eq!(stored.find_in(&[right.clone(), left.clone()]), Some(1));
        assert_eq!(left.find_in(std::slice::from_ref(&stored)), None);
        assert!(stored.lacks_serial_of(&left));
        assert!(!stored.lacks_serial_of(&right), "it may be another stick");
        assert!(!left.lacks_serial_of(&left));
    }

    #[test]
    fn another_model_or_serial_is_not_the_device() {
        let stored = stick(Some("A1"), "/dev/input/event5");
        let other_model = DeviceIdentity::new(VKB.0, 0x0201, Some("A1"), "/dev/input/event5");
        let other_serial = stick(Some("B2"), "/dev/input/event5");
        assert_eq!(stored.find_in(&[other_model, other_serial]), None);
    }
}
