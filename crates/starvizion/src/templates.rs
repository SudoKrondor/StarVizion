//! The Vizlets and HoloFrames that come with StarVizion (Refactor slices 29 and 31c, D60): the cards under Vizlets and
//! Template in the Library. People learn from them how a Vizlet is made, so each has as few nodes and wires as it can.
//!
//! They are made here, with the functions the editor uses for the same drop or click, and kept in the database in a
//! section of their own, which [`crate::storage`] fills again when [`NUMBER`] is another. Using one makes the user's
//! own copy.

use std::num::NonZeroU16;

use starvizion_input::SignalKind;
use starvizion_model::{
    DeviceIdentity, DeviceNode, Endpoint, Engram, FIELD_POSITION_X, FIELD_POSITION_Y,
    FIELD_ROTATION, GraphPosition, HoloFrame, Join, Kinesis, Library, Local, Look, NodeId,
    NodeKind, Point, Port, Preset, Rgba, RowsView, Saved, SavedKind, SavedSummary, Section,
    SignalNaming, Synapse, Template, TextAlignment, TextGrowth, Units, Vizlet, WholeHoloFrame,
    WholeVizlet, WindowPosition, WindowSize,
};
use starvizion_provider_api::Description;
use starvizion_streaming::{Feed, MixedChat};

use crate::arrangement::Arrangement;
use crate::graph_editor::new_window;
use crate::many_buttons;
use crate::plugins;
use crate::vizlet_picture::Picture;
use crate::when_pressed::{self, Effect};
use crate::{example_picture, synapse_rows};

/// Which set of templates this is. Raise it with every change to one of them: only then are those in a database
/// that has an older set replaced.
pub const NUMBER: u32 = 16;

/// A Vizlet that comes with StarVizion.
#[derive(Debug, Clone)]
pub struct VizletTemplate {
    pub whole: WholeVizlet,
    /// What it is for and what it needs, for its card.
    pub description: String,
}

/// A HoloFrame that comes with StarVizion.
struct HoloFrameTemplate {
    name: &'static str,
    /// The templates of the Vizlets in it, and where the window of each is to the others.
    vizlets: &'static [(&'static str, (f32, f32))],
    description: &'static str,
}

/// Makes the template of a Vizlet with this name.
type Make = fn(&str) -> VizletTemplate;

/// How each is made, by its name.
const TEMPLATES: [(&str, Make); 10] = [
    ("YouTube Chat", youtube_chat),
    ("Twitch Chat", twitch_chat),
    ("Streaming Chat", streaming_chat),
    ("Super Chat on Top", super_chat_on_top),
    ("Throttle Gauge", throttle_gauge),
    ("Throttle Bar", throttle_bar),
    ("Stick Radar", stick_radar),
    ("Button Lights", button_lights),
    ("Range Rings", range_rings),
    ("Dot Grid", dot_grid),
];

/// The HoloFrames, of Vizlets that are templates too (Krondor, 2026-12-31).
const HOLOFRAMES: [HoloFrameTemplate; 2] = [
    HoloFrameTemplate {
        name: "Flight Deck",
        vizlets: &[
            ("Stick Radar", (120.0, 40.0)),
            ("Throttle Bar", (0.0, 0.0)),
            ("Button Lights", (400.0, 40.0)),
        ],
        description: "Your stick, throttle and buttons side by side. Needs a stick with buttons and a throttle: pick \
                      yours in each Vizlet.",
    },
    HoloFrameTemplate {
        name: "Streaming",
        vizlets: &[
            ("Streaming Chat", (120.0, 0.0)),
            ("Stick Radar", (0.0, 320.0)),
            ("Button Lights", (280.0, 320.0)),
        ],
        description: "Your chat, and under it your stick and its buttons. Needs YouTube or Twitch: connect it under \
                      Input sources. Needs a stick with buttons: pick yours in each Vizlet.",
    },
];

const ORANGE: Rgba = Rgba::opaque(0xFF, 0x71, 0x00);
const STEEL: Rgba = Rgba::opaque(0x9F, 0xB4, 0xC8);
const CYAN: Rgba = Rgba::opaque(0x49, 0xC4, 0xE8);

/// A vendor no real device has, so a template's device is a missing one until the user picks their own (D65).
const NO_VENDOR: u16 = 0xFFFF;

/// Where the nodes of a kind stand on the graph, from left to right.
const ENGRAMS: f32 = 0.0;
const SOURCES: f32 = 380.0;
const SYNAPSES: f32 = 760.0;
const VIZLET: f32 = 1260.0;

/// Every template, made now.
pub fn all() -> Vec<Template> {
    let vizlets = vizlets().into_iter().map(|template| Template {
        saved: Saved::Vizlet(Box::new(template.whole)),
        description: template.description,
    });
    let holoframes = HOLOFRAMES.iter().map(|template| Template {
        saved: Saved::HoloFrame(Box::new(holoframe(template))),
        description: template.description.to_owned(),
    });
    vizlets.chain(holoframes).collect()
}

/// Every template of a Vizlet, made now.
pub fn vizlets() -> Vec<VizletTemplate> {
    TEMPLATES.iter().map(|(name, make)| make(name)).collect()
}

/// The template of a Vizlet called `name`, made now.
fn vizlet(name: &str) -> Option<VizletTemplate> {
    let (_, make) = TEMPLATES.iter().find(|(other, _)| *other == name)?;
    Some(make(name))
}

fn holoframe(template: &HoloFrameTemplate) -> WholeHoloFrame {
    let mut holoframe = HoloFrame::new(template.name);
    let vizlets = template.vizlets.iter().map(|&(name, (x, y))| {
        let mut whole = vizlet(name).expect("it is made of templates").whole;
        whole.vizlet.window.position = WindowPosition { x, y };
        holoframe.put_in(whole.vizlet.id());
        whole
    });
    WholeHoloFrame {
        vizlets: vizlets.collect(),
        holoframe,
    }
}

/// What `template` draws with examples, in a window of its size: of a HoloFrame, the Vizlet at `place` in it. `None`
/// if there is no such template.
pub fn picture(template: &SavedSummary, place: usize) -> Option<(Picture, WindowSize)> {
    let name = match template.kind {
        SavedKind::HoloFrame => {
            let mut all = HOLOFRAMES.iter();
            let found = all.find(|other| other.name == template.name)?;
            found.vizlets.get(place)?.0
        }
        _ => &template.name,
    };
    example_picture::of_vizlet(&vizlet(name)?.whole)
}

fn youtube_chat(name: &str) -> VizletTemplate {
    let youtube = (starvizion_youtube::description(), "YouTubeChatHistory");
    live_chat(
        name,
        youtube,
        "Your live chat, the newest line at the bottom. Needs YouTube: connect it under Input sources.",
    )
}

fn twitch_chat(name: &str) -> VizletTemplate {
    let twitch = (starvizion_twitch::description(), "TwitchChatHistory");
    live_chat(
        name,
        twitch,
        "Your Twitch chat, the newest line at the bottom. Needs Twitch: connect it under Input sources.",
    )
}

/// The chats of both platforms, in the order the lines came (D111).
fn streaming_chat(name: &str) -> VizletTemplate {
    let streaming = (MixedChat::description(), "StreamingChatHistory");
    live_chat(
        name,
        streaming,
        "Your YouTube and Twitch chat as one, the newest line at the bottom. Needs YouTube or Twitch: connect them \
         under Input sources.",
    )
}

/// The latest chat lines of a plugin, its `history`, as one text that grows upwards, so the newest is at the bottom.
fn live_chat(
    name: &str,
    (plugin, history): (&Description, &str),
    description: &str,
) -> VizletTemplate {
    let mut making = Making::new(name, (420.0, 300.0));
    let words = making.engram(chat_text(), 0.0);
    let chat = making.plugin(plugin, &["chat.history"], 0.0);
    let place = making.kinesis(from_the_left("Chat Place", 0.94), 420.0);
    let synapse = making.synapse(Synapse::new("Show Chat"), 0.0);
    making.attach(&[words, place, chat], synapse);
    making.formula(synapse, "Canvas", history);
    making.done(&[synapse], description)
}

/// The chat, and above it the Super Chat that has its turn, in the colour of its tier. Both Synapses use one Engram.
fn super_chat_on_top(name: &str) -> VizletTemplate {
    let mut making = Making::new(name, (420.0, 380.0));
    let mut words = chat_text();
    words.set_in_synapse("FontSize", true);
    words.set_in_synapse("LinesGrow", true);
    let words = making.engram(words, 0.0);
    let youtube = making.plugin(
        starvizion_youtube::description(),
        &[
            "chat.history",
            "superchat.author",
            "superchat.message",
            "superchat.amount",
            "superchat.colour",
            "superchat.waiting",
            "superchat.showing",
        ],
        0.0,
    );
    let top = making.kinesis(from_the_left("Super Chat Place", -0.94), 640.0);
    let bottom = making.kinesis(from_the_left("Chat Place", 0.94), 1140.0);
    let super_chat = making.synapse(Synapse::new("Show Super Chat"), 0.0);
    making.attach(&[words, top, youtube], super_chat);
    making.formula(
        super_chat,
        "Canvas",
        "YouTubeSuperchatShowing ? YouTubeSuperchatAuthor + \"  \" + YouTubeSuperchatAmount\n\
         + \"\\n\" + YouTubeSuperchatMessage\n\
         + (YouTubeSuperchatWaiting > 0 ? \"\\n+ \" + format(YouTubeSuperchatWaiting, 0) + \" waiting\" : \"\")\n\
         : \"\"",
    );
    making.formula(super_chat, "Colour", "YouTubeSuperchatColour");
    making.formula(super_chat, "FontSize", "24");
    making.formula(super_chat, "LinesGrow", "Down");
    let chat = making.synapse(Synapse::new("Show Chat"), 1140.0);
    making.attach(&[words, bottom, youtube], chat);
    making.formula(chat, "Canvas", "YouTubeChatHistory");
    making.done(
        &[super_chat, chat],
        "Super Chats one after the other, above your live chat. Needs YouTube: connect it under Input sources.",
    )
}

/// The words of a chat: white with a dark edge, so they can be read on anything.
fn chat_text() -> Engram {
    let mut engram = engram("Chat Text", "Text canvas", Rgba::WHITE);
    let text = engram.text_mut().expect("a Text canvas is a text");
    text.alignment = TextAlignment::Left;
    text.grows = TextGrowth::Up;
    engram.set_number("FontSize", 18.0);
    engram.look.outline = true;
    engram.look.outline_color = Some(Rgba::BLACK);
    engram
}

/// A Kinesis that puts a text's left edge near the window's, and its `down` as far down as that. Its box ends at the
/// window's right edge, so the lines wrap there however wide the window is made.
fn from_the_left(name: &str, down: f64) -> Kinesis {
    let mut kinesis = still(name);
    (kinesis.pivot_x, kinesis.position_x) = (-1.0, -0.94);
    kinesis.position_y = down;
    kinesis
}

/// An I-bar and a marker beside it that the throttle moves. Both look at the window's shape, and lie down when it is
/// wider than it is tall (D60).
fn throttle_gauge(name: &str) -> VizletTemplate {
    let mut making = Making::new(name, (140.0, 300.0));
    let bar = making.engram(i_bar(), 0.0);
    let marker = making.engram(shape("Marker", "Triangle", ORANGE, (18.0, 18.0)), 800.0);
    let throttle = making.device("Throttle", &["Throttle"], 0, 1220.0);
    let turn = making.kinesis(driven("Turn I-Bar", &[FIELD_ROTATION]), 0.0);
    let mut moves = driven(
        "Move Marker",
        &[FIELD_POSITION_X, FIELD_POSITION_Y, FIELD_ROTATION],
    );
    (moves.x_units, moves.y_units) = (Units::Pixels, Units::Pixels);
    let moves = making.kinesis(moves, 800.0);

    let mut fit = Synapse::new("Fit I-Bar");
    fit.locals = vec![local("Reach", "max(VizletWidth, VizletHeight) * 0.4")];
    let fit = making.synapse(fit, 0.0);
    making.attach(&[bar, turn], fit);
    for top in ["P1Y", "P2Y", "P3Y"] {
        making.formula(fit, top, "-Reach");
    }
    for bottom in ["P4Y", "P5Y", "P6Y"] {
        making.formula(fit, bottom, "Reach");
    }
    making.formula(fit, FIELD_ROTATION, "VizletWidth > VizletHeight ? 90 : 0");

    let mut follow = Synapse::new("Follow Throttle");
    follow.locals = vec![local("Lying", "VizletWidth > VizletHeight")];
    let follow = making.synapse(follow, 920.0);
    making.attach(&[marker, moves], follow);
    making.axis((throttle, 1, "Throttle"), (follow, FIELD_POSITION_Y));
    making.formula(
        follow,
        FIELD_POSITION_X,
        "Lying ? Throttle * VizletWidth * 0.4 : -18",
    );
    making.formula(
        follow,
        FIELD_POSITION_Y,
        "Lying ? -18 : Throttle * VizletHeight * -0.4",
    );
    making.formula(follow, FIELD_ROTATION, "Lying ? 180 : 90");
    making.done(
        &[follow, fit],
        "Stands up or lies down with its window. Needs a throttle: pick yours on its node.",
    )
}

/// One Path that draws an I, whose points' Y a Synapse sets.
fn i_bar() -> Engram {
    let mut bar = engram("I-Bar", "Path", STEEL);
    let points = [
        (-12.0, -120.0),
        (12.0, -120.0),
        (0.0, -120.0),
        (0.0, 120.0),
        (-12.0, 120.0),
        (12.0, 120.0),
    ];
    let points = points.map(|(x, y)| (None, Point::new(x, y)));
    bar.set_path_points(points.into());
    // WHY: the lines of an I meet in a T, which one line back and forth would not draw with straight ends.
    for start_of_line in [2, 4] {
        let after_break = true;
        let join = Join {
            after_break,
            ..Join::default()
        };
        bar.set_join(start_of_line, join);
    }
    bar.set_number("Thickness", 3.0);
    bar.set_in_synapse("Colour", false);
    for point in 1..=6 {
        bar.set_in_synapse(&format!("P{point}Y"), true);
    }
    bar
}

/// A bar that grows from the bottom of its window.
fn throttle_bar(name: &str) -> VizletTemplate {
    let mut making = Making::new(name, (100.0, 300.0));
    let mut bar = shape("Bar", "Rectangle", ORANGE, (50.0, 150.0));
    bar.set_in_synapse("Height", true);
    let bar = making.engram(bar, 0.0);
    let throttle = making.device("Throttle", &["Throttle"], 0, 500.0);
    let mut stand = still("Stand on Bottom");
    (stand.position_y, stand.pivot_y) = (1.0, 1.0);
    let stand = making.kinesis(stand, 0.0);
    let synapse = making.synapse(Synapse::new("Fill Bar"), 0.0);
    making.attach(&[bar, stand], synapse);
    making.axis((throttle, 1, "Throttle"), (synapse, "Height"));
    making.formula(synapse, "Height", "(Throttle + 1) / 2 * VizletHeight");
    making.done(
        &[synapse],
        "A bar that fills with the throttle. Needs a throttle: pick yours on its node.",
    )
}

/// A dot that a stick's two axes move over rings.
fn stick_radar(name: &str) -> VizletTemplate {
    let mut making = Making::new(name, (260.0, 260.0));
    let dot = making.engram(shape("Dot", "Circle", ORANGE, (18.0, 18.0)), 0.0);
    let rings = making.engram(grid("Rings", "Polar grid"), 600.0);
    let stick = making.device("Stick", &["Roll", "Pitch"], 0, 410.0);
    let places = [FIELD_POSITION_X, FIELD_POSITION_Y];
    let moves = making.kinesis(driven("Move Dot", &places), 0.0);
    let synapse = making.synapse(Synapse::new("Follow Stick"), 0.0);
    making.attach(&[dot, moves], synapse);
    making.axis((stick, 1, "Roll"), (synapse, FIELD_POSITION_X));
    making.axis((stick, 2, "Pitch"), (synapse, FIELD_POSITION_Y));
    making.done(
        &[synapse, rings],
        "A dot that follows a stick. Needs a stick: pick yours on its node.",
    )
}

/// One circle, drawn once for each of eight buttons and filled while its button is pressed (D100).
fn button_lights(name: &str) -> VizletTemplate {
    let mut making = Making::new(name, (260.0, 260.0));
    let light = making.engram(shape("Light", "Circle", ORANGE, (40.0, 40.0)), 0.0);
    let stick = making.device("Stick", &[], 8, 0.0);
    let synapse = making.synapse(Synapse::new("Light Buttons"), 0.0);
    making.attach(&[light], synapse);
    making.buttons((stick, 8), synapse, Effect::FillIn);
    // WHY: a little smaller than fits, or the edge would cut the outlines.
    let mut smaller = making.synapse_at(synapse);
    many_buttons::arrange(&mut smaller, Arrangement::Ring { radius: 100.0 });
    making.library.insert_synapse(smaller);
    making.done(
        &[synapse],
        "Eight lights, one for each button. Needs a stick with buttons: pick yours on its node.",
    )
}

/// Rings that fill the window: an Engram straight in the Vizlet.
fn range_rings(name: &str) -> VizletTemplate {
    let mut making = Making::new(name, (300.0, 300.0));
    let mut rings = grid("Rings", "Polar grid");
    rings.set_number("Spokes", 12.0);
    let rings = making.engram(rings, 0.0);
    making.done(&[rings], "Rings and spokes that fill the window.")
}

/// Dots that fill the window: an Engram straight in the Vizlet.
fn dot_grid(name: &str) -> VizletTemplate {
    let mut making = Making::new(name, (400.0, 240.0));
    let mut dots = grid("Dots", "Dot grid");
    dots.set_number("Columns", 10.0);
    dots.set_number("Rows", 6.0);
    dots.set_number("DotSize", 4.0);
    let dots = making.engram(dots, 0.0);
    making.done(&[dots], "Dots that fill the window.")
}

fn engram(name: &str, preset: &str, colour: Rgba) -> Engram {
    let preset = Preset::named(preset).expect("the shape picker has it");
    Engram::new(name, preset, Look::solid(colour))
}

/// A shape of this width and height, its colour its own.
fn shape(name: &str, preset: &str, colour: Rgba, (width, height): (f64, f64)) -> Engram {
    let mut engram = engram(name, preset, colour);
    engram.set_number("Width", width);
    engram.set_number("Height", height);
    engram.set_in_synapse("Colour", false);
    engram
}

fn grid(name: &str, preset: &str) -> Engram {
    engram(name, preset, CYAN)
}

/// A Kinesis that no Synapse changes.
fn still(name: &str) -> Kinesis {
    driven(name, &[])
}

/// A Kinesis with In Synapse on for `properties` only.
fn driven(name: &str, properties: &[&str]) -> Kinesis {
    let mut kinesis = Kinesis::new(name);
    for place in [FIELD_POSITION_X, FIELD_POSITION_Y] {
        kinesis.set_in_synapse(place, false);
    }
    for property in properties {
        kinesis.set_in_synapse(property, true);
    }
    kinesis
}

fn local(name: &str, expression: &str) -> Local {
    Local {
        name: name.to_owned(),
        expression: expression.to_owned(),
    }
}

/// A template being made. What it is asked to do always works, or the template is wrong: a test makes each.
struct Making {
    vizlet: Vizlet,
    library: Library,
}

impl Making {
    fn new(name: &str, (width, height): (f32, f32)) -> Making {
        let size = WindowSize::new(width, height).expect("a template's window has a size");
        let window = new_window(size, WindowPosition::default());
        Making {
            vizlet: Vizlet::new(name, "", window),
            library: Library::default(),
        }
    }

    fn add(&mut self, kind: NodeKind, x: f32, y: f32) -> NodeId {
        let at = GraphPosition { x, y };
        let added = self.vizlet.graph.add_node(kind, at, &self.library);
        added.expect("each node is added once")
    }

    fn engram(&mut self, engram: Engram, y: f32) -> NodeId {
        let kind = NodeKind::Engram(engram.id());
        self.library.insert_engram(engram);
        self.add(kind, ENGRAMS, y)
    }

    fn kinesis(&mut self, kinesis: Kinesis, y: f32) -> NodeId {
        let kind = NodeKind::Kinesis(kinesis.id());
        let has_pivot = (kinesis.pivot_x, kinesis.pivot_y) != (0.0, 0.0);
        self.library.insert_kinesis(kinesis);
        let node = self.add(kind, SOURCES, y);
        self.fold(node, &[Section::Transitions, Section::Animations]);
        if !has_pivot {
            self.fold(node, &[Section::Pivot]);
        }
        node
    }

    fn synapse(&mut self, synapse: Synapse, y: f32) -> NodeId {
        let kind = NodeKind::Synapse(synapse.id());
        self.library.insert_synapse(synapse);
        let node = self.add(kind, SYNAPSES, y);
        self.fold(node, &[Section::WhenPressed]);
        let filled = self.vizlet.graph.set_rows_view(node, RowsView::Filled);
        filled.expect("it was just added");
        node
    }

    /// Folds what a template does not use of a node, so what it uses is seen.
    fn fold(&mut self, node: NodeId, sections: &[Section]) {
        for &section in sections {
            let folded = self.vizlet.graph.toggle_section(node, section);
            folded.expect("it was just added");
        }
    }

    /// The plugin of `description` with only `items` on, and only their groups open.
    fn plugin(&mut self, description: &Description, items: &[&str], y: f32) -> NodeId {
        let mut node = plugins::new_node(description);
        for group in &description.groups {
            let mut is_used = false;
            for item in &group.items {
                let on = items.contains(&item.id.as_str());
                node.switch(&item.id, on);
                is_used |= on;
            }
            if node.is_folded(&group.id) == is_used {
                node.toggle_group(&group.id);
            }
        }
        self.add(NodeKind::Plugin(node), SOURCES, y)
    }

    /// A device nobody has, with these names for its axes, which shows as missing. It goes under everything else in
    /// its column, as the user's own may have a much taller node.
    fn device(&mut self, model: &str, axes: &[&str], buttons: u16, y: f32) -> NodeId {
        // WHY: two devices of one template would need products of their own; none has two.
        let identity = DeviceIdentity::new(NO_VENDOR, NO_VENDOR, None, "template");
        let count = u16::try_from(axes.len()).expect("a device has few axes");
        let mut device = DeviceNode::new(identity, model, count, buttons);
        device.signals = (1..)
            .zip(axes)
            .map(|(axis, &name)| SignalNaming {
                kind: SignalKind::Axis,
                number: number(axis),
                name: name.to_owned(),
            })
            .collect();
        self.add(NodeKind::Device(device), SOURCES, y)
    }

    fn connect(&mut self, from: Endpoint, to: Endpoint) {
        let connected = self.vizlet.graph.connect(from, to, &self.library);
        connected.expect("a template's wires fit");
    }

    fn synapse_at(&self, node: NodeId) -> Synapse {
        let synapse = synapse_rows::synapse_at(&self.vizlet.graph, &self.library, node);
        synapse.expect("it is a Synapse")
    }

    /// Lets `pieces` go on "drop here to attach" of the Synapse at `synapse`.
    fn attach(&mut self, pieces: &[NodeId], synapse: NodeId) {
        for &piece in pieces {
            let node = self.vizlet.graph.node(piece).expect("it was just added");
            let port = match node.kind {
                NodeKind::Kinesis(_) => Port::Kinesis,
                NodeKind::Plugin(_) => Port::Plugin,
                _ => {
                    let mut changed = self.synapse_at(synapse);
                    let object = changed.add_object();
                    self.library.insert_synapse(changed);
                    Port::Pin(object)
                }
            };
            let to = Endpoint {
                node: synapse,
                port,
            };
            self.connect(fixed(piece), to);
        }
    }

    /// Lets an axis go on the row `field` of a Synapse.
    fn axis(
        &mut self,
        (device, axis, name): (NodeId, u16, &str),
        (synapse, field): (NodeId, &str),
    ) {
        let from = Endpoint {
            node: device,
            port: Port::Signal(SignalKind::Axis, number(axis)),
        };
        let (graph, library) = (&mut self.vizlet.graph, &mut self.library);
        let plugged = synapse_rows::plug_row(graph, library, (synapse, field), from, name);
        plugged.expect("the row takes an axis");
    }

    /// Lets the first `count` buttons of a device go on WHEN PRESSED of a Synapse, and turns `effect` on.
    fn buttons(&mut self, (device, count): (NodeId, u16), synapse: NodeId, effect: Effect) {
        let button = |button: u16| {
            let port = Port::Signal(SignalKind::Button, number(button));
            let from = Endpoint { node: device, port };
            (from, format!("Button{button}"))
        };
        let buttons: Vec<(Endpoint, String)> = (1..=count).map(button).collect();
        let size = self.vizlet.window.size;
        let (graph, library) = (&mut self.vizlet.graph, &mut self.library);
        let plugged = when_pressed::plug(graph, library, synapse, &buttons, size);
        plugged.expect("the Synapse takes the buttons");
        let turned_on = when_pressed::turn_on(graph, library, synapse, effect);
        turned_on.expect("the effect shows on what is attached");
        self.fold(synapse, &[Section::WhenPressed]);
    }

    /// Types `formula` in the row `field` of a Synapse.
    fn formula(&mut self, synapse: NodeId, field: &str, formula: &str) {
        let mut changed = self.synapse_at(synapse);
        changed.slots.set_formula(field, Some(formula));
        self.library.insert_synapse(changed);
    }

    /// Plugs `drawings` into the Vizlet, the first in front.
    fn done(mut self, drawings: &[NodeId], description: &str) -> VizletTemplate {
        // WHY: with one drawing straight from its Engram there is nothing between them.
        let has_synapses = self.vizlet.graph.nodes().iter();
        let has_synapses = has_synapses
            .map(|node| &node.kind)
            .any(|kind| matches!(kind, NodeKind::Synapse(_)));
        let x = if has_synapses { VIZLET } else { SOURCES };
        let graph = &mut self.vizlet.graph;
        let layers = graph.set_layers(drawings.to_vec(), &self.library);
        layers.expect("each gives a drawing");
        graph.vizlet_node_position = GraphPosition { x, y: 0.0 };
        let id = self.vizlet.id();
        self.library.insert_vizlet(self.vizlet);
        let whole = self.library.whole_vizlet(id);
        VizletTemplate {
            whole: whole.expect("it was just put there"),
            description: description.to_owned(),
        }
    }
}

/// The one output of an Engram, a Kinesis, a plugin or a Synapse.
fn fixed(node: NodeId) -> Endpoint {
    Endpoint {
        node,
        port: Port::Fixed,
    }
}

fn number(number: u16) -> NonZeroU16 {
    NonZeroU16::new(number).expect("Signals are counted from 1")
}

#[cfg(test)]
mod tests {
    use eframe::egui::Rect;
    use starvizion_input::SignalValue;

    use super::*;
    use crate::device_names::DeviceNames;
    use crate::devices::{Devices, Presence};
    use crate::new_vizlet_place;
    use crate::pin_names;
    use crate::plugins::Plugins;
    use crate::runtime::Runtime;
    use crate::signal_table::{SignalTable, TriedSignals};
    use crate::streams::Streams;
    use crate::synapse_step::Readings;
    use crate::vizlet_picture::{self, DrawnEngram};

    /// A template in use as the user's own Vizlet, with no controller and nothing in the chat.
    struct Used {
        vizlet: Vizlet,
        library: Library,
        tried: TriedSignals,
        streams: Streams,
    }

    impl Used {
        fn new(name: &str) -> Used {
            let mut library = Library::default();
            let vizlet = library.add_copy(&vizlet(name).unwrap().whole);
            Used {
                vizlet,
                library,
                tried: TriedSignals::default(),
                streams: Streams::for_tests(),
            }
        }

        fn resized(mut self, width: f32, height: f32) -> Used {
            self.vizlet.window.size = WindowSize::new(width, height).unwrap();
            self.library.insert_vizlet(self.vizlet.clone());
            self
        }

        /// The template with its first axis held at `value`.
        fn at(mut self, value: f64) -> Used {
            let graph = &self.vizlet.graph;
            let device = graph.nodes().iter().find(|node| is_device(&node.kind));
            let port = Port::Signal(SignalKind::Axis, number(1));
            let node = device.unwrap().id;
            let signal = graph.signal_at(Endpoint { node, port }).unwrap();
            self.tried.hold(signal, SignalValue::Axis(value));
            self
        }

        fn run(&self) -> Runtime {
            let streams = self.streams.now();
            let plugins = streams.plugins();
            let signals = SignalTable::default();
            let readings = Readings {
                signals: &signals,
                plugins: Plugins::new(&plugins),
                tried: Some(&self.tried),
            };
            let mut runtime = Runtime::default();
            let shown = [self.vizlet.id()];
            runtime.update(&shown, &self.library, readings, 0.0, true);
            runtime
        }

        /// What it draws, back to front.
        fn drawn(&self) -> Vec<DrawnEngram> {
            self.run().drawn(self.vizlet.id()).cloned().collect()
        }

        /// The box around what it draws of the Engram called `name`, turned and placed.
        fn area_of(&self, name: &str) -> Rect {
            let drawn = self.drawn();
            let one = drawn.iter().find(|drawn| drawn.engram.name == name);
            let (_, corners) = vizlet_picture::boxed(one.unwrap(), self.vizlet.window.size);
            Rect::from_points(&corners)
        }
    }

    fn is_device(kind: &NodeKind) -> bool {
        matches!(kind, NodeKind::Device(_))
    }

    #[test]
    fn each_template_runs_on_a_clean_install_without_a_problem_and_says_what_it_needs() {
        for VizletTemplate { whole, description } in vizlets() {
            let name = &whole.vizlet.name;
            let used = Used::new(name);
            assert_eq!(used.run().problems(&used.library), [], "{name}");

            let graph = &used.vizlet.graph;
            let devices = Devices {
                names: &DeviceNames::default(),
                table: &SignalTable::default(),
                on_graph: &graph.device_identities(),
            };
            assert!(pin_names::sync(&used.vizlet, &used.library, devices).is_empty());
            let mut needs = false;
            for node in graph.nodes() {
                match &node.kind {
                    NodeKind::Device(device) => {
                        assert_eq!(devices.presence(device), Presence::Missing, "{name}");
                        needs = true;
                    }
                    NodeKind::Plugin(plugin) => {
                        // WHY: the chat of both has no connection of its own.
                        let of = match plugin.name.as_str() {
                            "Streaming" => "YouTube or Twitch",
                            one => one,
                        };
                        let what = format!("Needs {of}");
                        assert!(description.contains(&what), "{name}");
                        needs = true;
                    }
                    _ => {}
                }
            }
            assert_eq!(description.contains("Needs"), needs, "{name}");
            let saved = Saved::Vizlet(Box::new(whole.clone()));
            let (picture, _) = picture(&saved.summary(), 0).unwrap();
            assert!(
                !picture.layers.is_empty(),
                "{name} has something on its card"
            );
        }
    }

    #[test]
    fn a_holoframe_has_its_vizlets_beside_each_other_and_says_what_each_of_them_needs() {
        let all = all();
        let mut count = 0;
        for Template { saved, description } in &all {
            let Saved::HoloFrame(whole) = saved else {
                continue;
            };
            count += 1;
            let windows = whole.vizlets.iter();
            let windows = windows.map(|whole| new_vizlet_place::area(&whole.vizlet.window));
            let windows: Vec<Rect> = windows.collect();
            for (at, one) in windows.iter().enumerate() {
                for other in &windows[..at] {
                    assert!(!one.intersects(*other), "{}: {windows:?}", saved.name());
                }
                assert!(picture(&saved.summary(), at).is_some());
            }
            assert!(picture(&saved.summary(), windows.len()).is_none());
            let others = all.iter();
            for whole in &whole.vizlets {
                let name = &whole.vizlet.name;
                let own = others.clone().find(|other| other.saved.name() == name);
                for needed in ["YouTube or Twitch", "stick", "throttle"] {
                    let needs = &own.unwrap().description;
                    let needs = needs.split_once("Needs").unwrap().1;
                    if needs.contains(needed) {
                        assert!(description.contains(needed), "{}: {needed}", saved.name());
                    }
                }
            }
            let same_name = others.filter(|other| other.saved.name() == saved.name());
            assert_eq!(same_name.count(), 1);
        }
        assert_eq!(count, HOLOFRAMES.len());
    }

    #[test]
    fn a_line_tried_on_either_platform_shows_in_its_own_template_and_in_the_one_for_both() {
        use crate::plugins::Control;
        let shows = |name: &str| {
            let mut used = Used::new(name);
            used.streams.youtube.try_event("chat");
            used.streams.mix();
            used.streams.twitch.try_event("chat");
            used.streams.mix();
            let mut drawn = used.drawn();
            let words = drawn[0].engram.text_mut().unwrap();
            words.content.clone()
        };
        let (youtube, twitch) = (
            "StarVizion test: o7 Commander!",
            "starvizion_test: o7 Commander!",
        );
        assert_eq!(shows("YouTube Chat"), youtube);
        assert_eq!(shows("Twitch Chat"), twitch);
        assert_eq!(
            shows("Streaming Chat"),
            format!("YT {youtube}\nTW {twitch}")
        );
    }

    #[test]
    fn the_throttle_gauge_stands_and_its_marker_goes_up_beside_the_bar_pointing_at_it() {
        let gauge = |value| Used::new("Throttle Gauge").at(value);
        let bar = gauge(0.0).area_of("I-Bar");
        assert!(bar.height() > 230.0 && bar.width() < 40.0, "{bar:?}");
        assert!((bar.center().x - 70.0).abs() < 1.0);

        let [low, middle, full] = [-1.0, 0.0, 1.0].map(|value| gauge(value).area_of("Marker"));
        assert!(low.center().y > middle.center().y && middle.center().y > full.center().y);
        assert!(
            (full.center().y - bar.top()).abs() < 3.0,
            "{full:?} {bar:?}"
        );
        assert!((low.center().y - bar.bottom()).abs() < 3.0);
        assert!(middle.center().x < bar.center().x, "left of the bar");
        assert_eq!(turned(&gauge(0.0)), 90.0, "it points right");
    }

    #[test]
    fn the_throttle_gauge_lies_down_when_its_window_is_wider_than_it_is_tall() {
        let gauge = |value| Used::new("Throttle Gauge").resized(400.0, 140.0).at(value);
        let bar = gauge(0.0).area_of("I-Bar");
        assert!(bar.width() > 310.0 && bar.height() < 40.0, "{bar:?}");
        assert!((bar.center().y - 70.0).abs() < 1.0);

        let [low, middle, full] = [-1.0, 0.0, 1.0].map(|value| gauge(value).area_of("Marker"));
        assert!(low.center().x < middle.center().x && middle.center().x < full.center().x);
        assert!((full.center().x - bar.right()).abs() < 3.0);
        assert!((low.center().x - bar.left()).abs() < 3.0);
        assert!(middle.center().y < bar.center().y, "above the bar");
        assert_eq!(turned(&gauge(0.0)), 180.0, "it points down");
    }

    /// How far the marker is turned; at 0 it points up.
    fn turned(gauge: &Used) -> f64 {
        let drawn = gauge.drawn();
        let mut drawn = drawn.iter();
        let marker = drawn.find(|drawn| drawn.engram.name == "Marker");
        marker.unwrap().place.rotation
    }

    #[test]
    fn the_throttle_gauges_bar_is_one_path_and_its_marker_goes_through_a_synapse() {
        let used = Used::new("Throttle Gauge");
        let graph = &used.vizlet.graph;
        let mut paths = 0;
        for &layer in graph.layers() {
            let kind = &graph.node(layer).unwrap().kind;
            assert!(matches!(kind, NodeKind::Synapse(_)));
            let engrams = synapse_rows::engrams_reaching(graph, layer, &used.library);
            assert_eq!(engrams.len(), 1);
            paths += usize::from(engrams[0].preset() == "Path");
        }
        assert_eq!((graph.layers().len(), paths), (2, 1));
    }

    #[test]
    fn the_throttle_bar_fills_from_the_bottom() {
        let bar = |value| {
            let used = Used::new("Throttle Bar").at(value);
            let drawn = used.drawn().remove(0);
            let (bottom, _) = vizlet_picture::boxed(&drawn, used.vizlet.window.size);
            assert_eq!((drawn.place.pivot_y, bottom.y), (1.0, 300.0));
            drawn.engram.number("Height").unwrap().value
        };
        assert_eq!([-1.0, 0.0, 1.0].map(bar), [0.0, 150.0, 300.0]);
    }

    /// `text`, a template's, with its ids numbered in the order they come and without when it was made.
    fn without_ids_and_times(text: &str) -> String {
        let mut without_times = String::new();
        for (number, part) in text.split("created: ").enumerate() {
            let after = match number {
                0 => part,
                _ => part.split_once(", window").unwrap().1,
            };
            without_times += after;
        }
        let text = without_times;
        let mut ids: Vec<&str> = Vec::new();
        let mut same = String::new();
        for word in text.split_inclusive(|c: char| !c.is_ascii_hexdigit() && c != '-') {
            let id = word.get(..36).filter(|id| id.matches('-').count() == 4);
            let Some(id) = id else {
                same += word;
                continue;
            };
            let place = ids.iter().position(|other| *other == id);
            let place = place.unwrap_or_else(|| {
                ids.push(id);
                ids.len() - 1
            });
            same += &format!("{place}{}", &word[36..]);
        }
        same
    }

    /// A template changed without [`NUMBER`] would reach nobody who has started StarVizion before.
    #[test]
    fn a_template_that_changed_has_a_new_number() {
        let mut text = String::new();
        for template in all() {
            text += &without_ids_and_times(&format!("{template:?}"));
        }
        // FNV-1a, which gives the same in every Rust version.
        let fingerprint = text.bytes().fold(0xcbf2_9ce4_8422_2325, |sum: u64, byte| {
            (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        assert_eq!(
            (NUMBER, format!("{fingerprint:x}")),
            (16, "e23c7712d53814f6".to_owned()),
            "The templates, or what they are made of, changed. Raise NUMBER so they are replaced, and put both here"
        );
    }
}
