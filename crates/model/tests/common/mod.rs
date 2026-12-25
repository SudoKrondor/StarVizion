//! What the database tests share: a folder of their own, and a small Stick Dot Vizlet to save.

use std::num::NonZeroU16;
use std::path::PathBuf;

use starvizion_model::{
    Anchor, CaptureBackground, DeviceIdentity, DeviceNode, Endpoint, Engram, Gradient,
    GradientStop, GraphPosition, Library, Look, NeuroNode, NodeId, NodeKind, Paint, Port, Preset,
    Rgba, RowsView, Section, SettingValue, SignalKind, SignalNaming, Synapse, Units, ValueType,
    Vizlet, WholeVizlet, WindowPosition, WindowSettings, WindowSize,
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

    /// Where the test's database goes.
    pub fn database(&self) -> PathBuf {
        self.0.join("starvizion.db")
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
            .add_node(NodeKind::Device(stick()), at(0.0), &library)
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
        let roll = Endpoint {
            node: axis,
            port: Port::Signal(SignalKind::Axis, NonZeroU16::MIN),
        };
        graph.connect(roll, pin(xy, x), &library).unwrap();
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
        graph.toggle_section(bar, Section::Look).unwrap();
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

    pub fn whole(&self) -> WholeVizlet {
        WholeVizlet {
            vizlet: self.vizlet.clone(),
            synapses: vec![self.synapse.clone()],
            engrams: vec![self.engram.clone()],
            neuronodes: vec![self.neuronode.clone()],
        }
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
    look.fill_alpha = 0.75;
    look.outline = true;
    look.outline_color = Some(Rgba::WHITE);
    look.outline_alpha = 0.25;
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

/// A stick with nothing left as a new node has it, its axis 1 named.
fn stick() -> DeviceNode {
    let device = DeviceIdentity::new(0x231d, 0x0200, Some("A1"), "/dev/input/event5");
    let mut stick = DeviceNode::new(device, "Gladiator", 6, 33);
    stick.name = "Left stick".to_owned();
    stick.signals.push(SignalNaming {
        kind: SignalKind::Axis,
        number: NonZeroU16::MIN,
        name: "Roll".to_owned(),
    });
    stick.in_use_only = true;
    stick.toggle_group(4);
    stick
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
