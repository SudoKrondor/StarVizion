//! The user's own devices that Vizlets which are on use and that are not there: a quiet line each
//! in Problems (D65). A device the user never had is marked on its node only.

use starvizion_model::{DeviceIdentity, NodeKind, Vizlet};

use crate::device_names::DeviceNames;
use crate::devices::{Devices, Presence};
use crate::problems::InGraph;
use crate::signal_table::SignalTable;

#[derive(Debug, PartialEq, Eq)]
pub struct UnpluggedDevice {
    pub device: String,
    /// The names of the Vizlets that use it, each with the device's node there.
    pub vizlets: Vec<(String, InGraph)>,
}

/// One for each device, however many of the Vizlets `on` use it.
pub fn devices_of<'a>(
    on: impl Iterator<Item = &'a Vizlet>,
    names: &DeviceNames,
    table: &SignalTable,
) -> Vec<UnpluggedDevice> {
    let mut found: Vec<(DeviceIdentity, UnpluggedDevice)> = Vec::new();
    for vizlet in on {
        let on_graph = vizlet.graph.device_identities();
        let devices = Devices {
            names,
            table,
            on_graph: &on_graph,
        };
        for node in vizlet.graph.nodes() {
            let place = InGraph {
                vizlet: vizlet.id(),
                node: Some(node.id),
            };
            let NodeKind::Device(node) = &node.kind else {
                continue;
            };
            if devices.presence(node) != Presence::Unplugged {
                continue;
            }
            let known_as = devices.known_as(node).unwrap_or(&node.device);
            let index = found.iter().position(|(device, _)| device == known_as);
            let index = index.unwrap_or_else(|| {
                let device = devices.title(node);
                let vizlets = Vec::new();
                found.push((known_as.clone(), UnpluggedDevice { device, vizlets }));
                found.len() - 1
            });
            let vizlets = &mut found[index].1.vizlets;
            if vizlets.iter().all(|(_, used)| used.vizlet != place.vizlet) {
                vizlets.push((vizlet.name.clone(), place));
            }
        }
    }
    found.into_iter().map(|(_, unplugged)| unplugged).collect()
}

#[cfg(test)]
mod tests {
    use starvizion_input::{DeviceInfo, DeviceKey, InputEvent};
    use starvizion_model::{
        CaptureBackground, DeviceNode, GraphPosition, Library, WindowPosition, WindowSettings,
        WindowSize,
    };

    use super::*;

    fn stick(product: u16) -> DeviceNode {
        let identity = DeviceIdentity::new(0x231d, product, None, "usb-1");
        DeviceNode::new(identity, "Stick", 2, 2)
    }

    fn vizlet(name: &str, devices: &[DeviceNode]) -> Vizlet {
        let window = WindowSettings {
            size: WindowSize::new(300.0, 200.0).unwrap(),
            position: WindowPosition::default(),
            always_on_top: true,
            click_through: false,
            locked: false,
            overlay: true,
            capture_window: false,
            capture_background: CaptureBackground::Transparent,
            open_at_start: false,
            outline: false,
            transition: starvizion_model::Transition::default(),
        };
        let mut vizlet = Vizlet::new(name, "", window);
        for device in devices {
            let kind = NodeKind::Device(device.clone());
            let at = GraphPosition { x: 0.0, y: 0.0 };
            vizlet
                .graph
                .add_node(kind, at, &Library::default())
                .unwrap();
        }
        vizlet
    }

    #[test]
    fn an_unplugged_device_is_one_line_and_a_missing_one_none() {
        let (mine, never_had) = (stick(1), stick(2));
        let key = DeviceKey::new(1);
        let mut table = SignalTable::default();
        table.apply(InputEvent::DeviceAdded(DeviceInfo {
            key,
            name: "Stick".to_owned(),
            identity: mine.device.clone(),
            axes: vec![0.0; 2],
            buttons: vec![false; 2],
        }));
        let mut names = DeviceNames::default();
        names.devices_seen(&table);
        names.set_device_name(&mine.device, &table, "Left".to_owned());
        let on = [
            vizlet("Panel", &[mine.clone(), mine.clone(), never_had]),
            vizlet("Speed", &[mine]),
        ];
        assert_eq!(devices_of(on.iter(), &names, &table), []);

        table.apply(InputEvent::DeviceRemoved(key));
        let first_node = |vizlet: &Vizlet| {
            let place = InGraph {
                vizlet: vizlet.id(),
                node: Some(vizlet.graph.nodes()[0].id),
            };
            (vizlet.name.clone(), place)
        };
        let expected = UnpluggedDevice {
            device: "Left".to_owned(),
            vizlets: on.iter().map(first_node).collect(),
        };
        assert_eq!(devices_of(on.iter(), &names, &table), [expected]);
    }
}
