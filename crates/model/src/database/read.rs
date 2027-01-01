//! Reading what is saved: the list of Vizlets, the HoloFrames, which of them are on, and one Vizlet with every part of
//! it.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::num::NonZeroU16;

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension as _, Params, Row, params};
use uuid::Uuid;

use super::words::{self, Word};
use super::write::{FIXED, GLIA, KINESIS, OLD_SIGNAL, PIN, PLUGIN, TRIGGER};
use super::{DatabaseError, ReadSaved, ReadVizlet, RowError, unknown_word, word};
use crate::engram::StoredEngram;
use crate::graph::{Cortex, CortexId, NodeId};
use crate::plugin_node::TriggerId;
use crate::replacement::{FormerDevice, OldSignal, OldSignalId, Replacement, ReplacementId};
use crate::synapse::{Copies, PinId};
use crate::{
    Anchor, Area, Audio, CUSTOM_PRESET, CaptureBackground, Coordinate, Custom, DeviceIdentity,
    DeviceNode, Endpoint, Engram, EngramId, Glia, GliaId, Gradient, GradientStop, Graph,
    GraphPosition, GraphSize, Grid, HoloFrame, HoloFrameId, HoloFrameNode, ItemId, Join, Kinesis,
    KinesisId, Length, Library, Line, Local, Look, Node, NodeKind, Part, PartCounts, Path,
    PluginNode, PluginState, Point, Port, Rgba, RowInput, Saved, SavedCortex, SavedKind,
    SavedPlugin, SavedSummary, Setting, SettingValue, Shape, ShowKind, ShowWhen, SignalKind,
    SignalNaming, Size, SizeLock, Slots, SoundFile, SwitchedOn, Synapse, SynapseId,
    TemplateSummary, Text, Transition, TurnedOnBy, ValueInput, Vizlet, VizletId, VizletSummary,
    WholeCortex, WholeHoloFrame, WholeVizlet, WindowPosition, WindowSettings, WindowSize, Wire,
};

pub(super) fn summaries(connection: &Connection) -> Result<Vec<VizletSummary>, RowError> {
    let query = "SELECT id, name, open_at_start FROM items JOIN windows ON item_id = id \
                 WHERE section = 'mine' AND kind = 'vizlet' ORDER BY name";
    list(connection, query, [], |row| {
        Ok(VizletSummary {
            id: VizletId(uuid(row, 0)?),
            name: row.get(1)?,
            open_at_start: row.get(2)?,
        })
    })
}

/// Every one of the user's HoloFrames, by name.
pub(super) fn holoframes(connection: &Connection) -> Result<Vec<HoloFrame>, RowError> {
    let query = "SELECT id FROM items JOIN holoframes ON item_id = id \
                 WHERE section = 'mine' ORDER BY name";
    let ids = list(connection, query, [], |row| Ok(HoloFrameId(uuid(row, 0)?)))?;
    let holoframes = ids.into_iter().map(|id| holoframe(connection, id));
    holoframes.collect()
}

/// One HoloFrame: the user's, one in the User Library, or a template.
pub(super) fn holoframe(connection: &Connection, id: HoloFrameId) -> Result<HoloFrame, RowError> {
    let item = &id.to_string();
    let states = show_states(connection, item)?;
    let query = "SELECT name, x, y, visibility, open_at_start \
                 FROM items JOIN holoframes ON item_id = id WHERE id = ?1";
    let mut holoframe = one(connection, query, [item], |row| {
        let name: String = row.get(0)?;
        let mut holoframe = HoloFrame::new(&name);
        holoframe.move_node(&HoloFrameNode::HoloFrame, position(row, 1)?);
        holoframe.show_when = show_when(word(row, 3)?, &states);
        holoframe.open_at_start = row.get(4)?;
        Ok(holoframe)
    })?;
    holoframe.id = id;
    let query = "SELECT plugin, x, y FROM holoframe_plugins WHERE item_id = ?1 ORDER BY position";
    let plugins = list(connection, query, [item], |row| {
        Ok((row.get::<_, String>(0)?, position(row, 1)?))
    })?;
    for (plugin, place) in plugins {
        holoframe.put_plugin_in(&plugin, Some(place));
    }
    let query = "SELECT vizlet, x, y FROM holoframe_vizlets WHERE item_id = ?1 ORDER BY position";
    let vizlets = list(connection, query, [item], |row| {
        Ok((VizletId(uuid(row, 0)?), position(row, 1)?))
    })?;
    for (vizlet, place) in vizlets {
        holoframe.put_in_at(vizlet, place);
    }
    Ok(holoframe)
}

pub(super) fn switched_on(connection: &Connection) -> Result<SwitchedOn, RowError> {
    let mut on = SwitchedOn::default();
    let query = "SELECT item_id, by_user FROM shown_vizlets ORDER BY position";
    let vizlets = list(connection, query, [], |row| {
        let by = if row.get(1)? {
            TurnedOnBy::User
        } else {
            TurnedOnBy::HoloFrame
        };
        Ok((VizletId(uuid(row, 0)?), by))
    })?;
    for (vizlet, by) in vizlets {
        on.turn_on(vizlet, by);
    }
    let query = "SELECT item_id FROM holoframes WHERE is_on = 1";
    for id in list(connection, query, [], |row| uuid(row, 0))? {
        on.mark_holoframe_on(HoloFrameId(id));
    }
    Ok(on)
}

/// Everything in the User Library, by name.
pub(super) fn saved_summaries(connection: &Connection) -> Result<Vec<SavedSummary>, RowError> {
    let query = "SELECT id, name, kind FROM items \
                 WHERE section = 'library' AND inside IS NULL ORDER BY name";
    let mut saved = list(connection, query, [], summary_row)?;
    for summary in &mut saved {
        what_is_in(connection, summary)?;
    }
    Ok(saved)
}

/// A row of an item's id, name and kind, without what is in it.
fn summary_row(row: &Row<'_>) -> Result<SavedSummary, RowError> {
    Ok(SavedSummary {
        id: ItemId(uuid(row, 0)?),
        name: row.get(1)?,
        kind: word(row, 2)?,
        parts: PartCounts::default(),
        vizlets: Vec::new(),
    })
}

fn what_is_in(connection: &Connection, summary: &mut SavedSummary) -> Result<(), RowError> {
    match summary.kind {
        SavedKind::Cortex => summary.parts = part_counts(connection, &summary.id.to_string())?,
        SavedKind::HoloFrame => {
            let holoframe = holoframe(connection, HoloFrameId(summary.id.0))?;
            summary.vizlets = holoframe.vizlets().collect();
        }
        _ => {}
    }
    Ok(())
}

/// How many nodes of each kind the Cortex `item` has.
fn part_counts(connection: &Connection, item: &str) -> Result<PartCounts, RowError> {
    let query = "SELECT COUNT(*) FILTER (WHERE kind = 'device'), \
                 COUNT(*) FILTER (WHERE kind = 'plugin'), \
                 COUNT(*) FILTER (WHERE kind = 'engram'), \
                 COUNT(*) FILTER (WHERE kind = 'kinesis'), \
                 COUNT(*) FILTER (WHERE kind = 'glia'), \
                 COUNT(*) FILTER (WHERE kind = 'synapse') \
                 FROM nodes WHERE item_id = ?1";
    one(connection, query, [item], |row| {
        Ok(PartCounts {
            devices: row.get(0)?,
            plugins: row.get(1)?,
            engrams: row.get(2)?,
            kineses: row.get(3)?,
            glias: row.get(4)?,
            synapses: row.get(5)?,
        })
    })
}

/// Which set of templates is there; 0 is none yet.
pub(super) fn templates_number(connection: &Connection) -> Result<u32, rusqlite::Error> {
    connection.query_row("SELECT templates FROM about", [], |row| row.get(0))
}

/// The Vizlets and HoloFrames that come with StarVizion, by name.
pub(super) fn templates(connection: &Connection) -> Result<Vec<TemplateSummary>, RowError> {
    let query = "SELECT id, name, kind, description FROM items \
                 WHERE section = 'template' AND inside IS NULL ORDER BY name";
    let mut templates = list(connection, query, [], |row| {
        Ok(TemplateSummary {
            saved: summary_row(row)?,
            description: row.get(3)?,
        })
    })?;
    for template in &mut templates {
        what_is_in(connection, &mut template.saved)?;
    }
    Ok(templates)
}

/// The numbers of the nodes that could not be read, of each item read.
type Unread = HashMap<ItemId, HashSet<u32>>;

/// One thing in the User Library, a template, or one of the user's HoloFrames, and what could not be read of it.
pub(super) fn saved(
    connection: &Connection,
    id: ItemId,
) -> Result<(ReadSaved, Unread), DatabaseError> {
    let item = &id.to_string();
    let query = "SELECT kind, name FROM items WHERE id = ?1";
    let (kind, name): (SavedKind, String) = one(connection, query, [item], |row| {
        Ok((word(row, 0)?, row.get(1)?))
    })?;
    if kind == SavedKind::Vizlet {
        let (read, unread) = vizlet(connection, VizletId(id.0))?;
        let read = ReadSaved {
            saved: Saved::Vizlet(Box::new(read.vizlet)),
            problems: read.problems,
        };
        return Ok((read, Unread::from([(id, unread)])));
    }
    if kind == SavedKind::HoloFrame {
        return whole_holoframe(connection, HoloFrameId(id.0));
    }
    if kind == SavedKind::Cortex {
        let (read, unread) = cortex(connection, id)?;
        return Ok((read, Unread::from([(id, unread)])));
    }
    let query = "SELECT number, name, kind, layer, cortex FROM nodes WHERE item_id = ?1";
    let row = one(connection, query, [item], node_row)?;
    let place = Place {
        connection,
        item,
        node: row.number,
    };
    let (node, part) = place.node(&row)?;
    let part = match (part, node.kind) {
        (Some(part), _) => part,
        (None, NodeKind::Plugin(node)) => Part::Plugin(SavedPlugin { id, name, node }),
        (None, _) => return Err(unknown_word(&row.kind).into()),
    };
    let read = ReadSaved {
        saved: Saved::Part(Box::new(part)),
        problems: Vec::new(),
    };
    Ok((read, Unread::new()))
}

/// A HoloFrame with all its Vizlets, and what could not be read of each.
///
/// # Errors
///
/// Also if one of the Vizlets cannot be read, which it names.
fn whole_holoframe(
    connection: &Connection,
    id: HoloFrameId,
) -> Result<(ReadSaved, Unread), DatabaseError> {
    let holoframe = holoframe(connection, id)?;
    let (mut vizlets, mut problems, mut all_unread) = (Vec::new(), Vec::new(), Unread::new());
    for id in holoframe.vizlets() {
        let (read, unread) = match vizlet(connection, id) {
            Ok(read) => read,
            Err(DatabaseError::Failed(why)) => {
                let query = "SELECT COALESCE(name_inside, name) FROM items WHERE id = ?1";
                let name: String = one(connection, query, [id.to_string()], |row| Ok(row.get(0)?))?;
                let why = format!("its Vizlet \"{name}\" could not be read: {why}");
                return Err(DatabaseError::Failed(why));
            }
            Err(error) => return Err(error),
        };
        let name = &read.vizlet.vizlet.name;
        problems.extend((read.problems.iter()).map(|problem| format!("in \"{name}\", {problem}")));
        vizlets.push(read.vizlet);
        all_unread.insert(id.into(), unread);
    }
    let whole = WholeHoloFrame { holoframe, vizlets };
    let read = ReadSaved {
        saved: Saved::HoloFrame(Box::new(whole)),
        problems,
    };
    Ok((read, all_unread))
}

/// A Cortex in the User Library, and the numbers of its nodes that could not be read.
fn cortex(connection: &Connection, id: ItemId) -> Result<(ReadSaved, HashSet<u32>), DatabaseError> {
    let mut graph = Graph::default();
    let read = graph_rows(connection, &id.to_string(), &mut graph)?;
    let mut parts = Library::default();
    for part in read.parts {
        parts.insert_part(part);
    }
    let whole = WholeCortex::of(graph, parts)
        .ok_or_else(|| RowError::Invalid("its Cortex is missing".to_owned()))?;
    let saved = ReadSaved {
        saved: Saved::Cortex(Box::new(SavedCortex { id, whole })),
        problems: read.problems,
    };
    Ok((saved, read.unread))
}

/// The picture on an item's card, a PNG; `None` if it has none.
pub(super) fn picture(
    connection: &Connection,
    id: ItemId,
) -> Result<Option<Vec<u8>>, rusqlite::Error> {
    connection
        .prepare_cached("SELECT png FROM pictures WHERE item_id = ?1")?
        .query_row([id.to_string()], |row| row.get(0))
        .optional()
}

/// The Vizlet, and the numbers of its nodes that could not be read.
pub(super) fn vizlet(
    connection: &Connection,
    id: VizletId,
) -> Result<(ReadVizlet, HashSet<u32>), DatabaseError> {
    let item = &id.to_string();
    let mut whole = WholeVizlet {
        vizlet: vizlet_row(connection, id, item)?,
        synapses: Vec::new(),
        engrams: Vec::new(),
        kineses: Vec::new(),
        glias: Vec::new(),
    };
    let read = graph_rows(connection, item, &mut whole.vizlet.graph)?;
    for part in read.parts {
        match part {
            Part::Synapse(synapse) => whole.synapses.push(synapse),
            Part::Engram(engram) => whole.engrams.push(engram),
            Part::Kinesis(kinesis) => whole.kineses.push(kinesis),
            Part::Glia(glia) => whole.glias.push(glia),
            // WHY: a plugin's node is all in the graph; `Place::node` gives no part for it.
            Part::Plugin(_) => {}
        }
    }
    let vizlet = ReadVizlet {
        vizlet: whole,
        problems: read.problems,
    };
    Ok((vizlet, read.unread))
}

/// What came with the nodes of a graph.
struct ReadGraph {
    /// The Synapses, Engrams, Kineses and Glias they refer to, in the order of the nodes.
    parts: Vec<Part>,
    /// A line for each node that could not be read.
    problems: Vec<String>,
    /// The numbers of those nodes.
    unread: HashSet<u32>,
}

/// Reads the nodes of `item`, and all that hangs on them, into `graph`.
fn graph_rows(
    connection: &Connection,
    item: &str,
    graph: &mut Graph,
) -> Result<ReadGraph, DatabaseError> {
    let mut read = ReadGraph {
        parts: Vec::new(),
        problems: Vec::new(),
        unread: HashSet::new(),
    };
    let rows = list(
        connection,
        "SELECT number, name, kind, layer, cortex FROM nodes WHERE item_id = ?1 ORDER BY number",
        [item],
        node_row,
    )?;
    let mut cortexes = cortexes(connection, item)?;
    let mut layers = Vec::new();
    for row in rows {
        let place = Place {
            connection,
            item,
            node: row.number,
        };
        let node = match place.node(&row) {
            Ok((node, part)) => {
                read.parts.extend(part);
                node
            }
            Err(RowError::Sql(error)) => return Err(error.into()),
            Err(RowError::Invalid(why)) => {
                let name = match row.name.as_str() {
                    "" => format!("node {}", row.number),
                    name => format!("\"{name}\""),
                };
                let problem = format!("{name} could not be read and was left out: {why}");
                read.problems.push(problem);
                read.unread.insert(row.number);
                continue;
            }
        };
        if let Some(layer) = row.layer {
            layers.push((layer, node.id));
        }
        let mut all = cortexes.iter_mut();
        if let Some(cortex) = all.find(|cortex| Some(cortex.id.0) == row.cortex) {
            cortex.members.push(node.id);
        }
        graph.nodes.push(node);
    }
    layers.sort_unstable_by_key(|&(layer, _)| layer);
    graph.layers = layers.into_iter().map(|(_, node)| node).collect();
    graph.cortexes = cortexes;
    graph.replacements = replacements(connection, item)?;
    graph.wires = wires(connection, item)?;
    // WHY: a wire of a node that was left out has nothing to hold on to. The database keeps it.
    let is_unread = |end: Endpoint| read.unread.contains(&end.node.0);
    graph
        .wires
        .retain(|wire| !is_unread(wire.from) && !is_unread(wire.to));
    Ok(read)
}

struct NodeRow {
    number: u32,
    name: String,
    kind: String,
    layer: Option<u32>,
    cortex: Option<u32>,
}

fn node_row(row: &Row<'_>) -> Result<NodeRow, RowError> {
    Ok(NodeRow {
        number: row.get(0)?,
        name: row.get(1)?,
        kind: row.get(2)?,
        layer: row.get(3)?,
        cortex: row.get(4)?,
    })
}

fn vizlet_row(connection: &Connection, id: VizletId, item: &str) -> Result<Vizlet, RowError> {
    let tags = list(
        connection,
        "SELECT tag FROM vizlet_tags WHERE item_id = ?1 ORDER BY position",
        [item],
        |row| Ok(row.get(0)?),
    )?;
    let states = show_states(connection, item)?;
    let window = window(connection, item)?;
    one(
        connection,
        "SELECT COALESCE(name_inside, name), created_at, author, visibility, node_x, node_y, next_node, \
         node_width, node_height \
         FROM items JOIN vizlets ON item_id = id WHERE id = ?1",
        [item],
        |row| {
            let created: String = row.get(1)?;
            Ok(Vizlet {
                id,
                name: row.get(0)?,
                tags,
                author: row.get(2)?,
                created: created
                    .parse::<Timestamp>()
                    .map_err(|error| RowError::Invalid(error.to_string()))?,
                window,
                show_when: show_when(word(row, 3)?, &states),
                graph: Graph {
                    vizlet_node_position: position(row, 4)?,
                    vizlet_node_size: GraphSize {
                        width: row.get(7)?,
                        height: row.get(8)?,
                    },
                    next_node: row.get(6)?,
                    ..Graph::default()
                },
            })
        },
    )
}

/// The states a Vizlet or a HoloFrame is shown or hidden by.
fn show_states(connection: &Connection, item: &str) -> Result<Vec<PluginState>, RowError> {
    let query = "SELECT plugin, state FROM show_states WHERE item_id = ?1 ORDER BY position";
    list(connection, query, [item], |row| {
        Ok(PluginState {
            plugin: row.get(0)?,
            state: row.get(1)?,
        })
    })
}

fn show_when(kind: ShowKind, states: &[PluginState]) -> ShowWhen {
    let mut when = ShowWhen::new(kind);
    for state in states {
        when.set(state, true);
    }
    when
}

fn window(connection: &Connection, item: &str) -> Result<WindowSettings, RowError> {
    one(
        connection,
        "SELECT x, y, width, height, on_top, click_through, locked, overlay, capture_window, \
         capture_background, open_at_start, outline, transition, transition_seconds FROM windows WHERE item_id = ?1",
        [item],
        |row| {
            Ok(WindowSettings {
                position: WindowPosition {
                    x: row.get(0)?,
                    y: row.get(1)?,
                },
                size: WindowSize::new(row.get(2)?, row.get(3)?).map_err(invalid)?,
                always_on_top: row.get(4)?,
                click_through: row.get(5)?,
                locked: row.get(6)?,
                overlay: row.get(7)?,
                capture_window: row.get(8)?,
                capture_background: match optional_colour(row, 9)? {
                    Some(colour) => CaptureBackground::Solid(colour),
                    None => CaptureBackground::Transparent,
                },
                open_at_start: row.get(10)?,
                outline: row.get(11)?,
                transition: Transition {
                    kind: word(row, 12)?,
                    seconds: row.get(13)?,
                },
            })
        },
    )
}

/// The Cortexes, their members still to be filled in.
fn cortexes(connection: &Connection, item: &str) -> Result<Vec<Cortex>, RowError> {
    let query = "SELECT number, name, is_open, x, y, width, height FROM cortexes \
                 WHERE item_id = ?1 ORDER BY number";
    list(connection, query, [item], |row| {
        Ok(Cortex {
            id: CortexId(row.get(0)?),
            name: row.get(1)?,
            members: Vec::new(),
            open: row.get(2)?,
            closed_position: position(row, 3)?,
            size: GraphSize {
                width: row.get(5)?,
                height: row.get(6)?,
            },
        })
    })
}

/// The devices others took the place of, each with its Signals.
fn replacements(connection: &Connection, item: &str) -> Result<Vec<Replacement>, RowError> {
    let mut replacements: Vec<Replacement> = Vec::new();
    let query = "SELECT replacement, position, vendor_id, product_id, serial, path, model, name, \
                 axes, buttons FROM replaced_devices WHERE item_id = ?1 \
                 ORDER BY replacement, position";
    let devices = list(connection, query, [item], |row| {
        let (replacement, position): (u32, u32) = (row.get(0)?, row.get(1)?);
        let serial: Option<String> = row.get(4)?;
        let path: String = row.get(5)?;
        let device = FormerDevice {
            device: DeviceIdentity::new(row.get(2)?, row.get(3)?, serial.as_deref(), &path),
            model: row.get(6)?,
            name: row.get(7)?,
            axes: row.get(8)?,
            buttons: row.get(9)?,
            signals: Vec::new(),
        };
        Ok((replacement, position, device))
    })?;
    let query = "SELECT signal, kind, number, name, now FROM replaced_signals \
                 WHERE item_id = ?1 AND replacement = ?2 AND position = ?3 ORDER BY signal";
    for (id, position, mut device) in devices {
        device.signals = list(connection, query, params![item, id, position], |row| {
            Ok(OldSignal {
                id: OldSignalId(row.get(0)?),
                kind: word(row, 1)?,
                number: row.get(2)?,
                name: row.get(3)?,
                now: row.get(4)?,
            })
        })?;
        let id = ReplacementId(id);
        match replacements.last_mut().filter(|last| last.id == id) {
            Some(last) => last.devices.push(device),
            None => replacements.push(Replacement {
                id,
                devices: vec![device],
            }),
        }
    }
    Ok(replacements)
}

fn wires(connection: &Connection, item: &str) -> Result<Vec<Wire>, RowError> {
    let query = "SELECT from_node, from_port, from_pin, to_node, to_port, to_pin FROM wires \
                 WHERE item_id = ?1 ORDER BY position";
    list(connection, query, [item], |row| {
        Ok(Wire {
            from: Endpoint {
                node: NodeId(row.get(0)?),
                port: port(row, 1)?,
            },
            to: Endpoint {
                node: NodeId(row.get(3)?),
                port: port(row, 4)?,
            },
        })
    })
}

/// The port in `column`, with its pin in the next one.
fn port(row: &Row<'_>, column: usize) -> Result<Port, RowError> {
    let port: String = row.get(column)?;
    Ok(match port.as_str() {
        FIXED => Port::Fixed,
        KINESIS => Port::Kinesis,
        GLIA => Port::Glia,
        PLUGIN => Port::Plugin,
        PIN => Port::Pin(PinId(row.get(column + 1)?)),
        OLD_SIGNAL => Port::Old(OldSignalId(row.get(column + 1)?)),
        TRIGGER => Port::Trigger(TriggerId(row.get(column + 1)?)),
        other => {
            let kind = SignalKind::from_word(other).ok_or_else(|| unknown_word(other))?;
            Port::Signal(kind, row.get(column + 1)?)
        }
    })
}

/// Which node is being read.
struct Place<'a> {
    connection: &'a Connection,
    item: &'a str,
    node: u32,
}

impl Place<'_> {
    /// Reads the node, and the Synapse, Engram, Kinesis or Glia it is.
    fn node(&self, row: &NodeRow) -> Result<(Node, Option<Part>), RowError> {
        let part_id = || self.one("SELECT part_id FROM nodes", "number", |row| uuid(row, 0));
        let name = &row.name;
        let (kind, part) = match row.kind.as_str() {
            "device" => (NodeKind::Device(self.device(name)?), None),
            "plugin" => (NodeKind::Plugin(self.plugin(name)?), None),
            "synapse" => {
                let id = SynapseId(part_id()?);
                let synapse = self.synapse(id, name)?;
                (NodeKind::Synapse(id), Some(Part::Synapse(synapse)))
            }
            "engram" => {
                let id = EngramId(part_id()?);
                let engram = self.engram(id, name)?;
                (NodeKind::Engram(id), Some(Part::Engram(engram)))
            }
            "kinesis" => {
                let id = KinesisId(part_id()?);
                let kinesis = self.kinesis(id, name)?;
                (NodeKind::Kinesis(id), Some(Part::Kinesis(kinesis)))
            }
            "glia" => {
                let id = GliaId(part_id()?);
                let glia = self.glia(id, name)?;
                (NodeKind::Glia(id), Some(Part::Glia(glia)))
            }
            other => return Err(unknown_word(other)),
        };
        let folded = list(
            self.connection,
            "SELECT section FROM folded_sections WHERE item_id = ?1 AND node = ?2",
            params![self.item, self.node],
            |row| word(row, 0),
        )?;
        let columns = "SELECT x, y, width, height, rows_view FROM nodes";
        let node = self.one(columns, "number", |row| {
            Ok(Node {
                id: NodeId(self.node),
                kind,
                position: position(row, 0)?,
                size: GraphSize {
                    width: row.get(2)?,
                    height: row.get(3)?,
                },
                rows_view: word(row, 4)?,
                folded: folded.into_iter().collect(),
            })
        })?;
        Ok((node, part))
    }

    /// The node's one row of a table; `number` is the column that says which node.
    fn one<T>(
        &self,
        select: &str,
        number: &str,
        read: impl FnOnce(&Row<'_>) -> Result<T, RowError>,
    ) -> Result<T, RowError> {
        let query = format!("{select} WHERE item_id = ?1 AND {number} = ?2");
        one(self.connection, &query, params![self.item, self.node], read)
    }

    /// The node's rows of a table that is a list, in its order.
    fn list<T>(
        &self,
        select: &str,
        read: impl FnMut(&Row<'_>) -> Result<T, RowError>,
    ) -> Result<Vec<T>, RowError> {
        let query = format!("{select} WHERE item_id = ?1 AND node = ?2 ORDER BY position");
        list(self.connection, &query, params![self.item, self.node], read)
    }

    fn device(&self, name: &str) -> Result<DeviceNode, RowError> {
        let of_node = "WHERE item_id = ?1 AND node = ?2";
        let signals = list(
            self.connection,
            &format!(
                "SELECT kind, number, name FROM device_node_signals {of_node} ORDER BY kind, number"
            ),
            params![self.item, self.node],
            |row| {
                Ok(SignalNaming {
                    kind: word(row, 0)?,
                    number: row.get(1)?,
                    name: row.get(2)?,
                })
            },
        )?;
        let open_groups = list(
            self.connection,
            &format!("SELECT button_group FROM open_button_groups {of_node}"),
            params![self.item, self.node],
            |row| Ok(row.get(0)?),
        )?;
        let columns = "SELECT vendor_id, product_id, serial, path, model, axes, buttons, \
                       in_use_only, replacement FROM device_nodes";
        self.one(columns, "node", |row| {
            let serial: Option<String> = row.get(2)?;
            let path: String = row.get(3)?;
            Ok(DeviceNode {
                device: DeviceIdentity::new(row.get(0)?, row.get(1)?, serial.as_deref(), &path),
                model: row.get(4)?,
                name: name.to_owned(),
                axes: row.get(5)?,
                buttons: row.get(6)?,
                signals,
                in_use_only: row.get(7)?,
                open_groups: open_groups.into_iter().collect(),
                replacement: row.get::<_, Option<u32>>(8)?.map(ReplacementId),
            })
        })
    }

    fn plugin(&self, name: &str) -> Result<PluginNode, RowError> {
        let of_node = "WHERE item_id = ?1 AND node = ?2";
        let items = list(
            self.connection,
            &format!("SELECT item, in_synapse, number FROM plugin_node_items {of_node}"),
            params![self.item, self.node],
            |row| {
                let item: String = row.get(0)?;
                let on: bool = row.get(1)?;
                let number: Option<NonZeroU16> = row.get(2)?;
                Ok((item, on, number))
            },
        )?;
        let folded = list(
            self.connection,
            &format!("SELECT plugin_group FROM folded_plugin_groups {of_node}"),
            params![self.item, self.node],
            |row| Ok(row.get::<_, String>(0)?),
        )?;
        let triggers = self.list("SELECT item FROM plugin_triggers", |row| {
            Ok(row.get::<_, String>(0)?)
        })?;
        let picks_off = list(
            self.connection,
            &format!("SELECT item, pick FROM plugin_picks_off {of_node}"),
            params![self.item, self.node],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )?;
        let plugin = self.one("SELECT plugin FROM plugin_nodes", "node", |row| {
            Ok(row.get::<_, String>(0)?)
        })?;
        let mut node = PluginNode::new(&plugin, name);
        for (item, on, number) in items {
            if on {
                node.switch(&item, true);
            }
            if let Some(number) = number {
                node.set_number(&item, number);
            }
        }
        node.folded = folded.into_iter().collect();
        node.triggers = triggers;
        node.picks_off = picks_off.into_iter().collect();
        Ok(node)
    }

    fn synapse(&self, id: SynapseId, name: &str) -> Result<Synapse, RowError> {
        let columns = "SELECT pin, name, value_type, unwired_value FROM synapse_inputs";
        let inputs = self.list(columns, |row| {
            Ok(ValueInput {
                id: PinId(row.get(0)?),
                name: row.get(1)?,
                value_type: word(row, 2)?,
                default: row.get(3)?,
            })
        })?;
        let objects = self.list("SELECT pin FROM synapse_objects", |row| {
            Ok(PinId(row.get(0)?))
        })?;
        let locals = self.list("SELECT name, formula FROM synapse_locals", |row| {
            Ok(Local {
                name: row.get(0)?,
                expression: row.get(1)?,
            })
        })?;
        let slots = self.slots()?;
        let columns = "SELECT next_pin, copies_on, copies_text, width, width_units, height, \
                       height_units, x, x_units, y, y_units, anchor_x, anchor_y FROM synapses";
        let (next_pin, copies, area) = self.one(columns, "node", |row| {
            let copies = Copies {
                on: row.get(1)?,
                text: row.get(2)?,
            };
            let length = |at| {
                Ok::<_, RowError>(Length {
                    value: row.get(at)?,
                    units: word(row, at + 1)?,
                })
            };
            let area = Area {
                width: length(3)?,
                height: length(5)?,
                x: length(7)?,
                y: length(9)?,
                anchor: Anchor {
                    x: row.get(11)?,
                    y: row.get(12)?,
                },
            };
            Ok((row.get(0)?, copies, area))
        })?;
        Ok(Synapse {
            id,
            name: name.to_owned(),
            inputs,
            objects,
            locals,
            slots,
            copies,
            area,
            next_pin,
        })
    }

    /// The formulas and the plugged rows.
    fn slots(&self) -> Result<Slots, RowError> {
        let mut slots = Slots::default();
        let formulas = self.list("SELECT property, formula FROM synapse_formulas", |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for (property, formula) in formulas {
            slots.set_formula(&property, Some(&formula));
        }
        let columns = "SELECT property, pin, inverted FROM synapse_rows";
        slots.rows = self.list(columns, |row| {
            Ok(RowInput {
                field: row.get(0)?,
                input: PinId(row.get(1)?),
                inverted: row.get(2)?,
            })
        })?;
        Ok(slots)
    }

    fn engram(&self, id: EngramId, name: &str) -> Result<Engram, RowError> {
        let settings = list(
            self.connection,
            "SELECT name, number, is_on, formula FROM engram_settings \
             WHERE item_id = ?1 AND node = ?2 ORDER BY position",
            params![self.item, self.node],
            |row| {
                let name: String = row.get(0)?;
                let value = match row.get(1)? {
                    Some(number) => SettingValue::Number(number),
                    None => SettingValue::OnOff(row.get(2)?),
                };
                Ok(Setting::read(name, value, row.get(3)?))
            },
        )?;
        let in_synapse = list(
            self.connection,
            "SELECT property FROM engram_in_synapse WHERE item_id = ?1 AND node = ?2",
            params![self.item, self.node],
            |row| Ok(row.get::<_, String>(0)?),
        )?;
        let mut preset: String =
            self.one("SELECT preset FROM engrams", "node", |row| Ok(row.get(0)?))?;
        let mut shape = self.shape()?;
        if let Shape::Custom(custom) = &mut shape
            && preset != CUSTOM_PRESET
        {
            custom.made_from = Some(std::mem::replace(&mut preset, CUSTOM_PRESET.to_owned()));
        }
        let stored = StoredEngram {
            id,
            name: name.to_owned(),
            shape,
            preset,
            settings,
            look: self.look()?,
            in_synapse: in_synapse.into_iter().collect(),
            size_lock: self.size_lock()?,
        };
        Engram::try_from(stored).map_err(RowError::Invalid)
    }

    fn kinesis(&self, id: KinesisId, name: &str) -> Result<Kinesis, RowError> {
        let in_synapse = list(
            self.connection,
            "SELECT property FROM kinesis_in_synapse WHERE item_id = ?1 AND node = ?2",
            params![self.item, self.node],
            |row| Ok(row.get::<_, String>(0)?),
        )?;
        let columns = "SELECT x_units, y_units, position_x, position_y, rotation, scale_x, \
                       scale_y, pivot_x, pivot_y, typewriter, fade_in, wave, wave_speed, \
                       slide_in, slide_from, shake, scroll_long, leave_same_way FROM kineses";
        let mut kinesis = self.one(columns, "node", |row| {
            Ok(Kinesis {
                id,
                name: name.to_owned(),
                x_units: word(row, 0)?,
                y_units: word(row, 1)?,
                position_x: row.get(2)?,
                position_y: row.get(3)?,
                rotation: row.get(4)?,
                scale_x: row.get(5)?,
                scale_y: row.get(6)?,
                pivot_x: row.get(7)?,
                pivot_y: row.get(8)?,
                typewriter: row.get(9)?,
                fade_in: row.get(10)?,
                wave: row.get(11)?,
                wave_speed: row.get(12)?,
                slide_in: row.get(13)?,
                slide_from: word(row, 14)?,
                shake: row.get(15)?,
                scroll_long: row.get(16)?,
                leave_same_way: row.get(17)?,
                in_synapse: BTreeSet::new(),
            })
        })?;
        for property in &in_synapse {
            kinesis.set_in_synapse(property, true);
        }
        Ok(kinesis)
    }

    fn glia(&self, id: GliaId, name: &str) -> Result<Glia, RowError> {
        let in_synapse = list(
            self.connection,
            "SELECT property FROM glia_in_synapse WHERE item_id = ?1 AND node = ?2",
            params![self.item, self.node],
            |row| Ok(row.get::<_, String>(0)?),
        )?;
        let middle = self.list(
            "SELECT number, at, colour FROM glia_gradient_stops",
            |row| {
                let stop = GradientStop {
                    position: row.get(1)?,
                    color: colour(row, 2)?,
                };
                Ok((row.get(0)?, stop))
            },
        )?;
        let columns = "SELECT opacity, shadow_alpha, shadow_x, shadow_y, shadow_colour, \
                       gradient_amount, gradient_kind, gradient_angle, gradient_start, \
                       gradient_end, outer_glow, outer_glow_colour, outer_glow_size, edge_fade, inner_glow, \
                       inner_glow_colour, inner_glow_size, shadow_blur, blur, blend_mode, \
                       tint_amount, tint_colour, pulse_amount, pulse_speed, flicker, gradient_over \
                       FROM glias";
        let mut glia = self.one(columns, "node", |row| {
            Ok(Glia {
                id,
                name: name.to_owned(),
                outer_glow: row.get(10)?,
                outer_glow_colour: optional_colour(row, 11)?,
                outer_glow_size: row.get(12)?,
                opacity: row.get(0)?,
                shadow_alpha: row.get(1)?,
                shadow_x: row.get(2)?,
                shadow_y: row.get(3)?,
                shadow_colour: colour(row, 4)?,
                edge_fade: row.get(13)?,
                inner_glow: row.get(14)?,
                inner_glow_colour: colour(row, 15)?,
                inner_glow_size: row.get(16)?,
                shadow_blur: row.get(17)?,
                blur: row.get(18)?,
                blend_mode: word(row, 19)?,
                tint_amount: row.get(20)?,
                tint_colour: colour(row, 21)?,
                pulse_amount: row.get(22)?,
                pulse_speed: row.get(23)?,
                flicker: row.get(24)?,
                gradient: Gradient {
                    amount: row.get(5)?,
                    kind: word(row, 6)?,
                    angle: row.get(7)?,
                    over: word(row, 25)?,
                    start: colour(row, 8)?,
                    end: colour(row, 9)?,
                    middle,
                },
                in_synapse: BTreeSet::new(),
            })
        })?;
        for property in &in_synapse {
            glia.set_in_synapse(property, true);
        }
        Ok(glia)
    }

    fn shape(&self) -> Result<Shape, RowError> {
        let columns = "SELECT x, x_formula, y, y_formula, bend, after_break FROM engram_points";
        let points = self.list(columns, |row| {
            let coordinate = |column| -> Result<Coordinate, RowError> {
                Ok(Coordinate {
                    value: row.get(column)?,
                    formula: row.get(column + 1)?,
                })
            };
            let point = Point {
                x: coordinate(0)?,
                y: coordinate(2)?,
            };
            let join = Join {
                bend: row.get(4)?,
                after_break: row.get(5)?,
            };
            Ok((point, join))
        })?;
        let columns = "SELECT shape, end_caps, text, font, alignment, grows, formula, \
                       grid_style, grid_size, sound_file, direction FROM engrams";
        self.one(columns, "node", |row| {
            let shape: String = row.get(0)?;
            Ok(match shape.as_str() {
                words::LINE => {
                    let points = points.into_iter().map(|(point, _)| point);
                    let points: Vec<Point> = points.collect();
                    let points = points.try_into().map_err(|points: Vec<Point>| {
                        let found = points.len();
                        RowError::Invalid(format!("a Line has 2 points, not {found}"))
                    })?;
                    Shape::Line(Line {
                        points,
                        end_caps: word(row, 1)?,
                    })
                }
                words::PATH => Shape::Path(Path::new(points)),
                words::TEXT_BOX => Shape::TextBox(text(row, row.get(2)?)?),
                words::TEXT_CANVAS => Shape::TextCanvas(text(row, String::new())?),
                words::GRID => Shape::Grid(Grid {
                    style: word(row, 7)?,
                    size: word(row, 8)?,
                }),
                words::CUSTOM => Shape::Custom(Custom {
                    formula: row.get(6)?,
                    made_from: None,
                }),
                words::AUDIO => {
                    let file: Option<String> = row.get(9)?;
                    let file = file.map(SoundFile::try_from).transpose();
                    Shape::Audio(Audio {
                        file: file.map_err(invalid)?,
                    })
                }
                plain => words::plain_shape(plain).ok_or_else(|| unknown_word(plain))?,
            })
        })
    }

    fn size_lock(&self) -> Result<Option<SizeLock>, RowError> {
        let columns =
            "SELECT sizes_locked, locked_width, locked_height, following_size FROM engrams";
        self.one(columns, "node", |row| {
            let follower: Option<String> = row.get(3)?;
            let follower = follower
                .map(|name| Size::named(&name).ok_or_else(|| unknown_word(&name)))
                .transpose()?;
            let sizes: (Option<f64>, Option<f64>) = (row.get(1)?, row.get(2)?);
            let lock = SizeLock {
                proportion: sizes.0.zip(sizes.1).map(<[f64; 2]>::from),
                follower,
            };
            let is_locked: bool = row.get(0)?;
            Ok(is_locked.then_some(lock))
        })
    }

    fn look(&self) -> Result<Look, RowError> {
        let columns = "SELECT fill, outline_thickness, colour, shown, \
                       fill_alpha, outline, outline_colour, \
                       outline_alpha, outline_align, outline_style, dash_spacing \
                       FROM engrams";
        self.one(columns, "node", |row| {
            Ok(Look {
                fill: row.get(0)?,
                color: colour(row, 2)?,
                fill_alpha: row.get(4)?,
                outline: row.get(5)?,
                outline_thickness: row.get(1)?,
                outline_align: word(row, 8)?,
                outline_style: word(row, 9)?,
                dash_spacing: row.get(10)?,
                outline_color: optional_colour(row, 6)?,
                outline_alpha: row.get(7)?,
                shown: row.get(3)?,
            })
        })
    }
}

/// The formatting of a Text box or a Text canvas in a `row` of the shape's columns, with the words
/// `content`.
fn text(row: &Row<'_>, content: String) -> Result<Text, RowError> {
    Ok(Text {
        content,
        font_family: row.get(3)?,
        direction: word(row, 10)?,
        alignment: word(row, 4)?,
        grows: word(row, 5)?,
    })
}

pub(super) fn one<T>(
    connection: &Connection,
    query: &str,
    values: impl Params,
    read: impl FnOnce(&Row<'_>) -> Result<T, RowError>,
) -> Result<T, RowError> {
    let mut statement = connection.prepare_cached(query)?;
    let mut rows = statement.query(values)?;
    match rows.next()? {
        Some(row) => read(row),
        None => Err(rusqlite::Error::QueryReturnedNoRows.into()),
    }
}

fn list<T>(
    connection: &Connection,
    query: &str,
    values: impl Params,
    mut read: impl FnMut(&Row<'_>) -> Result<T, RowError>,
) -> Result<Vec<T>, RowError> {
    let mut statement = connection.prepare_cached(query)?;
    let mut rows = statement.query(values)?;
    let mut found = Vec::new();
    while let Some(row) = rows.next()? {
        found.push(read(row)?);
    }
    Ok(found)
}

fn invalid(error: impl std::error::Error) -> RowError {
    RowError::Invalid(error.to_string())
}

fn uuid(row: &Row<'_>, column: usize) -> Result<Uuid, RowError> {
    let text: String = row.get(column)?;
    Uuid::parse_str(&text).map_err(invalid)
}

/// The X in `column` and the Y in the next one.
fn position(row: &Row<'_>, column: usize) -> Result<GraphPosition, RowError> {
    Ok(GraphPosition {
        x: row.get(column)?,
        y: row.get(column + 1)?,
    })
}

fn colour(row: &Row<'_>, column: usize) -> Result<Rgba, RowError> {
    let text: String = row.get(column)?;
    Rgba::try_from(text).map_err(invalid)
}

fn optional_colour(row: &Row<'_>, column: usize) -> Result<Option<Rgba>, RowError> {
    let text: Option<String> = row.get(column)?;
    text.map(Rgba::try_from).transpose().map_err(invalid)
}
