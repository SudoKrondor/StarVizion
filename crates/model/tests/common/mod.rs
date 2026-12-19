//! What the file tests share: a folder of their own, and a small Stick Dot Vizlet to save.

use std::num::NonZeroU16;
use std::path::{Path, PathBuf};

use starvizion_model::{
    Anchor, CaptureBackground, DeviceIdentity, Endpoint, Engram, Gradient, GradientStop,
    GraphPosition, Item, Library, Look, NeuroNode, NodeId, NodeKind, Paint, Port, Preset, Rgba,
    RowsView, SettingValue, Signal, SignalKind, Synapse, Units, ValueType, Vizlet, WindowPosition,
    WindowSettings, WindowSize,
};

/// An empty folder under the system's temporary folder, removed when dropped.
pub struct TempFolder(PathBuf);

impl TempFolder {
    pub fn new() -> TempFolder {
        let path = std::env::temp_dir().join(format!(
            "starvizion-test-{}",
            starvizion_model::VizletId::generate()
        ));
        std::fs::create_dir(&path).unwrap();
        TempFolder(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The names of the files in the folder, sorted.
    pub fn file_names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        // WHY: a test folder left behind in the temporary folder harms nothing.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One of each kind: an axis → XY Position (with an Orange Bar) → the Stick Dot NeuroNode.
pub struct StickDot {
    pub synapse: Synapse,
    pub engram: Engram,
    pub neuronode: NeuroNode,
    pub vizlet: Vizlet,
}

impl StickDot {
    pub fn new() -> StickDot {
        let mut synapse = Synapse::new("XY Position");
        let x = synapse.add_input("X", ValueType::Number);
        let width = synapse.add_input("VizletWidth", ValueType::Number);
        let object = synapse.add_object();
        synapse.add_output("Distance", ValueType::Number, "abs(X)");
        synapse.slots.x = Some("X".to_owned());
        synapse.slots.y_units = Units::Pixels;
        synapse.slots.set_setting("Width", "abs(X) * 200");
        let engram = orange_bar();
        let neuronode = NeuroNode::new("Stick Dot");
        let mut vizlet = Vizlet::new("Stick", "Krondor", window());
        vizlet.tags.push("hotas".to_owned());

        let library = library_of(&synapse, &engram, &neuronode);
        let graph = &mut vizlet.graph;
        let at = |x: f32| GraphPosition { x, y: 10.0 };
        let axis = graph
            .add_node(NodeKind::Signal(signal()), at(0.0), &library)
            .unwrap();
        let xy = graph
            .add_node(NodeKind::Synapse(synapse.id()), at(100.0), &library)
            .unwrap();
        let bar = graph
            .add_node(NodeKind::Engram(engram.id()), at(50.0), &library)
            .unwrap();
        let layer = graph
            .add_node(NodeKind::NeuroNode(neuronode.id()), at(200.0), &library)
            .unwrap();
        let fixed = |node| Endpoint {
            node,
            port: Port::Fixed,
        };
        let pin = |node, pin| Endpoint {
            node,
            port: Port::Pin(pin),
        };
        graph.connect(fixed(axis), pin(xy, x), &library).unwrap();
        // WHY: the Vizlet's width feeds the Synapse that draws on the Vizlet's own layer (D50).
        let vizlet_width = Endpoint {
            node: NodeId::VIZLET,
            port: Port::VizletWidth,
        };
        graph
            .connect(vizlet_width, pin(xy, width), &library)
            .unwrap();
        graph
            .connect(fixed(bar), pin(xy, object), &library)
            .unwrap();
        graph.connect(fixed(xy), fixed(layer), &library).unwrap();
        graph.set_layers(vec![layer], &library).unwrap();
        graph.set_rows_view(xy, RowsView::Filled).unwrap();
        graph
            .add_group("Dot", vec![xy, bar], at(80.0), &library)
            .unwrap();

        StickDot {
            synapse,
            engram,
            neuronode,
            vizlet,
        }
    }

    pub fn items(&self) -> [Item; 4] {
        [
            Item::Synapse(self.synapse.clone()),
            Item::Engram(self.engram.clone()),
            Item::NeuroNode(self.neuronode.clone()),
            Item::Vizlet(self.vizlet.clone()),
        ]
    }
}

/// A Bar with an edited setting, a gradient and a moved pivot, so every part of an Engram is
/// written and read.
fn orange_bar() -> Engram {
    let orange = Rgba::opaque(0xFF, 0x88, 0x00);
    let mut look = Look::solid(orange);
    look.opacity = 0.9;
    look.glow = 0.1;
    look.edge_line = 1.5;
    look.color = Paint::Gradient(
        Gradient::new(vec![
            GradientStop {
                position: 0.0,
                color: orange,
            },
            GradientStop {
                position: 0.25,
                color: Rgba::WHITE,
            },
            GradientStop {
                position: 1.0,
                color: Rgba::BLACK,
            },
        ])
        .unwrap(),
    );
    let mut engram = Engram::new("Orange Bar", Preset::named("Bar").unwrap(), look);
    let height = engram
        .settings_mut()
        .iter_mut()
        .find(|setting| setting.name() == "Height")
        .unwrap();
    height.set(SettingValue::Number(4.0)).unwrap();
    engram.anchors.pivot = Some(Anchor::new(0.5, -1.0).unwrap());
    engram
}

fn library_of(synapse: &Synapse, engram: &Engram, neuronode: &NeuroNode) -> Library {
    let mut library = Library::default();
    library.insert_synapse(synapse.clone());
    library.insert_engram(engram.clone());
    library.insert_neuronode(neuronode.clone());
    library
}

fn signal() -> Signal {
    Signal {
        device: DeviceIdentity::new(0x231d, 0x0200, Some("A1"), "/dev/input/event5"),
        kind: SignalKind::Axis,
        number: NonZeroU16::new(1).unwrap(),
    }
}

fn window() -> WindowSettings {
    WindowSettings {
        size: WindowSize::new(300.0, 120.5).unwrap(),
        position: WindowPosition { x: 40.0, y: -12.25 },
        always_on_top: true,
        click_through: true,
        locked: false,
        overlay: true,
        capture_window: true,
        capture_background: CaptureBackground::Solid(Rgba::BLACK),
        open_at_start: true,
    }
}
