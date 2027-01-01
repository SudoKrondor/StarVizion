//! Controllers Linux has that SDL leaves out without a word (`docs/signals-and-synapses.md`,
//! Controllers Linux does not show). SDL looks only at a device that udev marks as a joystick, and
//! only such a device may be read by the user who is logged in. A rule of the user's own sets both.

/// A model of controller that is attached and not read, until the user allows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadController {
    /// What the controller calls itself.
    pub name: String,
    /// What the user runs in a terminal, once, for this model to be read. StarVizion never runs it.
    pub command: String,
}

#[cfg(target_os = "linux")]
pub(crate) use linux::Lookout;

/// Never finds one: only Linux keeps a controller from the user.
#[cfg(not(target_os = "linux"))]
#[derive(Default)]
pub(crate) struct Lookout {}

#[cfg(not(target_os = "linux"))]
impl Lookout {
    pub(crate) fn news(&mut self) -> Option<Vec<UnreadController>> {
        None
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::collections::BTreeMap;
    use std::fs;
    use std::ops::Range;
    use std::path::Path;
    use std::time::{Duration, Instant};

    use tracing::info;

    use super::UnreadController;

    /// How long between two looks. WHY: SDL tells nothing about a device it leaves out, so this is
    /// how one that is plugged in later is found.
    const BETWEEN_LOOKS: Duration = Duration::from_secs(2);

    /// Looks for controllers that are not read, every two seconds.
    #[derive(Default)]
    pub(crate) struct Lookout {
        looked: Option<Instant>,
        found: Vec<UnreadController>,
    }

    impl Lookout {
        /// All controllers that are not read, if it is time to look and they are others than before.
        pub(crate) fn news(&mut self) -> Option<Vec<UnreadController>> {
            if self.looked.is_some_and(|at| at.elapsed() < BETWEEN_LOOKS) {
                return None;
            }
            self.looked = Some(Instant::now());
            let found = look(Path::new("/sys/class/input"), Path::new("/run/udev/data"));
            if found == self.found {
                return None;
            }
            for controller in found.iter().filter(|new| !self.found.contains(new)) {
                let (name, command) = (&controller.name, &controller.command);
                info!("Linux does not show \"{name}\" to StarVizion; to allow it, run: {command}");
            }
            self.found.clone_from(&found);
            Some(found)
        }
    }

    /// The controllers among `devices` that udev, whose notes are in `notes`, does not mark as
    /// joysticks: one for each model. Only reads text; no device is opened.
    fn look(devices: &Path, notes: &Path) -> Vec<UnreadController> {
        let Ok(entries) = fs::read_dir(devices) else {
            // WHY: a Linux without this list, such as some containers, has no controllers either.
            return Vec::new();
        };
        let names = entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok());
        let mut numbers: Vec<u32> = names
            .filter_map(|name| name.strip_prefix("event")?.parse().ok())
            .collect();
        numbers.sort_unstable();
        let mut models: BTreeMap<(u16, u16), Model> = BTreeMap::new();
        for number in numbers {
            // WHY: `None` is a device unplugged during the look, or one that is no such controller.
            let Some((ids, name)) = unread(&devices.join(format!("event{number}")), notes) else {
                continue;
            };
            let model = models.entry(ids).or_insert_with(|| Model {
                name,
                numbers: Vec::new(),
            });
            model.numbers.push(number);
        }
        let controllers = models.into_iter();
        controllers
            .map(|(ids, model)| UnreadController {
                command: command(ids, &model.numbers),
                name: model.name,
            })
            .collect()
    }

    struct Model {
        name: String,
        /// The numbers of its `/dev/input/event*`.
        numbers: Vec<u32>,
    }

    /// The vendor, the product and the name of the device listed at `event`, if it is a controller
    /// that udev has looked at and does not mark as a joystick.
    fn unread(event: &Path, notes: &Path) -> Option<((u16, u16), String)> {
        let node = fs::read_to_string(event.join("dev")).ok()?;
        let notes = fs::read_to_string(notes.join(format!("c{}", node.trim()))).ok()?;
        let has = |note: &str| notes.lines().any(|line| line == note);
        // WHY: without the first, udev is not done with a device just plugged in.
        if !has("E:ID_INPUT=1") || has("E:ID_INPUT_JOYSTICK=1") {
            return None;
        }
        let device = event.join("device");
        if !Inputs::of(&device)?.are_a_controllers() {
            return None;
        }
        let ids = (hex(&device, "id/vendor")?, hex(&device, "id/product")?);
        let name = fs::read_to_string(device.join("name")).unwrap_or_default();
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let name = if name.is_empty() {
            format!("Controller {:04x}:{:04x}", ids.0, ids.1)
        } else {
            name
        };
        Some((ids, name))
    }

    fn hex(device: &Path, file: &str) -> Option<u16> {
        let text = fs::read_to_string(device.join(file)).ok()?;
        u16::from_str_radix(text.trim(), 16).ok()
    }

    /// Adds a udev rule for the model, and has udev look again at the devices `numbers`.
    ///
    /// WHY: it runs as root, so nothing a device says of itself is in it but two numbers. The mark
    /// is what SDL goes by, and it acts only on "add". A keyboard or a mouse of the same model, as
    /// one device can be several, is left as it is. 65 comes after udev's own look at the inputs
    /// (60), and before access is given (70 and 73).
    fn command((vendor, product): (u16, u16), numbers: &[u32]) -> String {
        let nodes: String = numbers
            .iter()
            .map(|number| format!(" --name-match=/dev/input/event{number}"))
            .collect();
        format!(
            "echo 'SUBSYSTEM==\"input\", KERNEL==\"event*\", ATTRS{{id/vendor}}==\"{vendor:04x}\", \
             ATTRS{{id/product}}==\"{product:04x}\", ENV{{ID_INPUT_KEYBOARD}}!=\"1\", \
             ENV{{ID_INPUT_MOUSE}}!=\"1\", ENV{{ID_INPUT_JOYSTICK}}=\"1\", TAG+=\"uaccess\"' \
             | sudo tee /etc/udev/rules.d/65-starvizion-{vendor:04x}-{product:04x}.rules \
             && sudo udevadm control --reload \
             && sudo udevadm trigger --action=add{nodes}"
        )
    }

    // The numbers are those of Linux's `input-event-codes.h`.
    const USB: u16 = 0x03;
    const BLUETOOTH: u16 = 0x05;
    /// From ESC to D: a keyboard has all of them.
    const FIRST_KEYS: Range<usize> = 1..32;
    /// Every key of a keyboard.
    const KEYS: Range<usize> = 1..0x100;
    /// One each of groups of keys that a keyboard has and a controller has not: left Ctrl, Caps
    /// Lock, Num Lock, Insert, mute, calculator, files, mail, play and darker.
    const TELLING_KEYS: [usize; 10] = [29, 58, 69, 110, 113, 140, 144, 155, 164, 224];
    /// Buttons with a number and no meaning.
    const GENERAL_BUTTONS: Range<usize> = 0x100..0x110;
    const MOUSE_BUTTONS: Range<usize> = 0x110..0x120;
    /// Pens, fingers and touch.
    const TOUCH_BUTTONS: Range<usize> = 0x140..0x150;
    /// A joystick's and a gamepad's, a direction pad's, and a joystick's from the 17th on.
    const JOYSTICK_BUTTONS: [Range<usize>; 3] = [0x120..0x140, 0x220..0x224, 0x2c0..0x300];
    /// X to the last hat. After them come pressure, volume and the like.
    const JOYSTICK_AXES: Range<usize> = 0x00..0x18;
    const FINGER_AXES: Range<usize> = 0x2f..0x40;

    /// What a device can report, as the kernel lists it.
    struct Inputs {
        bus: u16,
        /// What the kernel knows it to be, such as a touchpad or an accelerometer.
        properties: Bits,
        keys: Bits,
        axes: Bits,
        /// Movements, such as a mouse's and its wheel's.
        movements: Bits,
    }

    impl Inputs {
        fn of(device: &Path) -> Option<Inputs> {
            Some(Inputs {
                bus: hex(device, "id/bustype")?,
                properties: Bits::read(&device.join("properties"))?,
                keys: Bits::read(&device.join("capabilities/key"))?,
                axes: Bits::read(&device.join("capabilities/abs"))?,
                movements: Bits::read(&device.join("capabilities/rel"))?,
            })
        }

        /// Whether they are a controller's, by systemd's rule (`udev-builtin-input_id.c`), but with
        /// what that leaves out: a single axis, X, Y and Z alone, and general buttons. When in
        /// doubt it is none, as a mouse or a keyboard may never be read, and must not be named.
        fn are_a_controllers(&self) -> bool {
            let on_a_cable_or_bluetooth = [USB, BLUETOOTH].contains(&self.bus);
            let points = self.movements.any()
                || self.properties.any()
                || self.keys.count(MOUSE_BUTTONS) > 0
                || self.keys.count(TOUCH_BUTTONS) > 0
                || self.axes.count(FINGER_AXES) > 0;
            if !on_a_cable_or_bluetooth || points || self.are_a_keyboards() {
                return false;
            }
            let buttons: usize = JOYSTICK_BUTTONS
                .map(|range| self.keys.count(range))
                .iter()
                .sum();
            let joystick = buttons + self.axes.count(JOYSTICK_AXES);
            if joystick >= 2 {
                return true;
            }
            let has_keys = self.keys.count(KEYS) > 0;
            !has_keys && (joystick == 1 || self.keys.count(GENERAL_BUTTONS) >= 2)
        }

        fn are_a_keyboards(&self) -> bool {
            let telling = TELLING_KEYS.iter().filter(|&&key| self.keys.has(key));
            self.keys.count(FIRST_KEYS) == FIRST_KEYS.len() || telling.count() >= 4
        }
    }

    /// A list of numbers as the kernel writes it: words of bits in hexadecimal, the highest first.
    struct Bits(Vec<usize>);

    impl Bits {
        fn read(file: &Path) -> Option<Bits> {
            Bits::parse(&fs::read_to_string(file).ok()?)
        }

        fn parse(text: &str) -> Option<Bits> {
            let words = text.split_whitespace().rev();
            let words = words.map(|word| usize::from_str_radix(word, 16).ok());
            words.collect::<Option<_>>().map(Bits)
        }

        fn has(&self, number: usize) -> bool {
            let width = usize::BITS as usize;
            let word = self.0.get(number / width);
            word.is_some_and(|word| word >> (number % width) & 1 == 1)
        }

        fn count(&self, range: Range<usize>) -> usize {
            range.filter(|&number| self.has(number)).count()
        }

        fn any(&self) -> bool {
            self.0.iter().any(|&word| word != 0)
        }
    }

    #[cfg(test)]
    mod tests {
        use std::path::PathBuf;

        use super::*;

        /// A made-up `/sys/class/input` and udev's notes, removed when dropped.
        struct Computer(PathBuf);

        /// The name, the bus, and the properties, keys, axes and movements as the kernel writes them.
        type Made<'a> = (&'a str, u16, [&'a str; 4]);

        const HANDBRAKE: Made = ("Handbrake", USB, ["0", "0", "4", "0"]);

        impl Computer {
            fn new(name: &str) -> Computer {
                let name = format!("starvizion-unread-{name}-{}", std::process::id());
                let folder = std::env::temp_dir().join(name);
                fs::create_dir_all(folder.join("devices")).unwrap();
                fs::create_dir_all(folder.join("notes")).unwrap();
                Computer(folder)
            }

            fn device(&self, number: u32, product: u16, (name, bus, inputs): Made) {
                let event = self.0.join(format!("devices/event{number}"));
                let device = event.join("device");
                fs::create_dir_all(device.join("id")).unwrap();
                fs::create_dir_all(device.join("capabilities")).unwrap();
                let [properties, keys, axes, movements] = inputs;
                let (bus, product) = (format!("{bus:04x}"), format!("{product:04x}"));
                for (file, text) in [
                    ("name", name),
                    ("id/bustype", &bus),
                    ("id/vendor", "1209"),
                    ("id/product", &product),
                    ("properties", properties),
                    ("capabilities/key", keys),
                    ("capabilities/abs", axes),
                    ("capabilities/rel", movements),
                ] {
                    fs::write(device.join(file), format!("{text}\n")).unwrap();
                }
                fs::write(event.join("dev"), format!("13:{number}\n")).unwrap();
            }

            fn note(&self, number: u32, notes: &str) {
                fs::write(self.0.join(format!("notes/c13:{number}")), notes).unwrap();
            }

            fn look(&self) -> Vec<UnreadController> {
                look(&self.0.join("devices"), &self.0.join("notes"))
            }
        }

        impl Drop for Computer {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        fn is_controller((_, bus, inputs): Made) -> bool {
            let [properties, keys, axes, movements] = inputs.map(|text| Bits::parse(text).unwrap());
            let inputs = Inputs {
                bus,
                properties,
                keys,
                axes,
                movements,
            };
            inputs.are_a_controllers()
        }

        #[test]
        fn a_controller_is_told_by_what_it_can_report() {
            let pedals = ("X, Y and Z, no buttons", USB, ["0", "0", "7", "0"]);
            let general = ("four general buttons", USB, ["0", "f 0 0 0 0", "0", "0"]);
            let one = (
                "one button",
                BLUETOOTH,
                ["0", "100000000 0 0 0 0", "0", "0"],
            );
            let stick = ("T.16000M", USB, ["0", "ffff00000000 0 0 0 0", "30063", "0"]);
            let with_keys = (
                "an axis, a button, Esc",
                USB,
                ["0", "100000000 0 0 0 2", "1", "0"],
            );
            for made in [HANDBRAKE, pedals, general, one, stick, with_keys] {
                assert!(is_controller(made), "{}", made.0);
            }
        }

        /// But for the last six, as they are on Krondor's computer (2026-12-31).
        #[test]
        fn nothing_else_is_taken_for_one() {
            let mouse_keys = "733eff 0 0 483ffff17aff32d bfd4444600000000 1 130ff38b17c007 \
                              ffff7bfad941dfff febeffdfffefffff fffffffffffffffe";
            let keyboard =
                "10000 0 0 0 7ffffffff ffffffffffffffff ffffffffffffffff fffffffffffffffe";
            for made in [
                ("lights", USB, ["0", "0", "10000000000", "0"]),
                ("mouse", USB, ["0", "ffff0000 0 0 0 0", "0", "1943"]),
                ("mouse's keys", USB, ["0", mouse_keys, "100000000", "1040"]),
                ("keyboard", USB, ["0", keyboard, "0", "0"]),
                (
                    "power button",
                    0x19,
                    ["0", "8000 10000000000000 0", "0", "0"],
                ),
                ("keyboard with axes", USB, ["0", keyboard, "3f", "0"]),
                ("touchpad", USB, ["5", "e520 10000 0 0 0 0", "3", "0"]),
                ("touchscreen", USB, ["2", "400 0 0 0 0 0", "3", "0"]),
                ("tablet's buttons", USB, ["0", "f 0 0 0 0", "3", "100"]),
                ("motion of a gamepad", USB, ["40", "0", "3f", "0"]),
                ("laptop's accelerometer", 0x19, ["0", "0", "7", "0"]),
            ] {
                assert!(!is_controller(made), "{}", made.0);
            }
        }

        #[test]
        fn one_that_udev_does_not_mark_is_named_and_then_no_more() {
            let computer = Computer::new("marked");
            computer.device(7, 0x0001, HANDBRAKE);
            assert_eq!(computer.look(), [], "udev is not done with it");

            computer.note(7, "I:1\nE:ID_INPUT=1\nE:ID_INPUT_ACCELEROMETER=1\n");
            let found = computer.look();
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].name, "Handbrake");

            computer.note(7, "I:1\nE:ID_INPUT=1\nE:ID_INPUT_JOYSTICK=1\n");
            assert_eq!(computer.look(), []);
        }

        #[test]
        fn two_alike_are_one_with_one_command() {
            let computer = Computer::new("alike");
            let named = |name| (name, HANDBRAKE.1, HANDBRAKE.2);
            for (number, product, made) in [
                (10, 0x0001, HANDBRAKE),
                (9, 0x0001, HANDBRAKE),
                (3, 0x0002, named("  ")),
            ] {
                computer.device(number, product, made);
                computer.note(number, "E:ID_INPUT=1\n");
            }
            let found = computer.look();
            let names: Vec<_> = found.iter().map(|one| one.name.as_str()).collect();
            assert_eq!(names, ["Handbrake", "Controller 1209:0002"]);
            let nodes = "--name-match=/dev/input/event9 --name-match=/dev/input/event10";
            assert!(found[0].command.ends_with(nodes));
        }

        #[test]
        fn the_command_has_nothing_the_device_says_but_its_numbers() {
            let computer = Computer::new("name");
            let bad = ("'; rm -rf ~ #", HANDBRAKE.1, HANDBRAKE.2);
            computer.device(7, 0xa001, bad);
            computer.note(7, "E:ID_INPUT=1\n");
            let expected = "echo 'SUBSYSTEM==\"input\", KERNEL==\"event*\", \
                ATTRS{id/vendor}==\"1209\", ATTRS{id/product}==\"a001\", \
                ENV{ID_INPUT_KEYBOARD}!=\"1\", ENV{ID_INPUT_MOUSE}!=\"1\", \
                ENV{ID_INPUT_JOYSTICK}=\"1\", TAG+=\"uaccess\"' \
                | sudo tee /etc/udev/rules.d/65-starvizion-1209-a001.rules \
                && sudo udevadm control --reload \
                && sudo udevadm trigger --action=add --name-match=/dev/input/event7";
            assert_eq!(computer.look()[0].command, expected);
        }
    }
}
