//! Writing a Vizlet, with every part of it, in one transaction.

use std::collections::{BTreeSet, HashMap, HashSet};

use rusqlite::{Transaction, params};

use super::words::{self, Word};
use crate::graph::NodeId;
use crate::{
    CaptureBackground, DeviceNode, Endpoint, Engram, FIELD_COLOUR, FIELD_TEXT, Glia, Graph,
    GraphPosition, GraphSize, HoloFrame, HoloFrameNode, ItemId, Kinesis, Node, NodeKind, Part,
    PluginNode, PluginState, Port, RowsView, Saved, SavedCortex, SavedKind, SettingValue, Shape,
    ShowWhen, Size, SizeLock, SoundFile, SwitchedOn, Synapse, Template, TurnedOnBy, Vizlet,
    WholeHoloFrame, WholeVizlet,
};

/// The number of the one node of a saved part.
const SAVED_NODE: u32 = 0;

type Written = Result<(), rusqlite::Error>;

/// The nodes of each item that could not be read.
type Unread = HashMap<ItemId, HashSet<u32>>;

/// Which node a row belongs to.
#[derive(Clone, Copy)]
struct Place<'a> {
    transaction: &'a Transaction<'a>,
    item: &'a str,
    node: u32,
}

pub(super) fn delete(transaction: &Transaction<'_>, id: ItemId) -> Written {
    transaction.execute("DELETE FROM items WHERE id = ?1", [id.to_string()])?;
    Ok(())
}

/// Takes an item's name away until [`vizlet`] or [`saved`] gives it its new one. An id is no other
/// item's name.
pub(super) fn park_name(transaction: &Transaction<'_>, id: ItemId) -> Written {
    transaction.execute("UPDATE items SET name = id WHERE id = ?1", [id.to_string()])?;
    Ok(())
}

/// Puts `on` in place of what was on. A Vizlet or HoloFrame that is not saved is left out.
pub(super) fn switched_on(transaction: &Transaction<'_>, on: &SwitchedOn) -> Written {
    transaction.execute("DELETE FROM shown_vizlets", [])?;
    for (position, &id) in on.vizlets().iter().enumerate() {
        let by_user = on.turned_on_by(id) == Some(TurnedOnBy::User);
        transaction.execute(
            "INSERT INTO shown_vizlets (item_id, position, by_user) \
             SELECT id, ?2, ?3 FROM items WHERE id = ?1",
            (id.to_string(), position, by_user),
        )?;
    }
    transaction.execute("UPDATE holoframes SET is_on = 0", [])?;
    for id in on.holoframes() {
        let query = "UPDATE holoframes SET is_on = 1 WHERE item_id = ?1";
        transaction.execute(query, [id.to_string()])?;
    }
    Ok(())
}

/// Puts `holoframe` in place of the HoloFrame as it was, but for whether it is on. A Vizlet in it that is not
/// saved is left out.
pub(super) fn holoframe(
    transaction: &Transaction<'_>,
    section: InSection,
    holoframe: &HoloFrame,
) -> Written {
    let item = &holoframe.id().to_string();
    let kind = (section, SavedKind::HoloFrame.word());
    item_row(transaction, item, kind, &holoframe.name, &super::now())?;
    let query = "INSERT OR IGNORE INTO holoframes (item_id) VALUES (?1)";
    transaction.execute(query, [item])?;
    let query = "UPDATE holoframes SET visibility = ?2, open_at_start = ?3 WHERE item_id = ?1";
    let kind = holoframe.show_when.kind.word();
    transaction.execute(query, (item, kind, holoframe.open_at_start))?;
    show_states(transaction, item, &holoframe.show_when)?;
    transaction.execute("DELETE FROM holoframe_plugins WHERE item_id = ?1", [item])?;
    transaction.execute("DELETE FROM holoframe_vizlets WHERE item_id = ?1", [item])?;
    for (position, (node, GraphPosition { x, y })) in holoframe.nodes().enumerate() {
        match node {
            HoloFrameNode::HoloFrame => transaction.execute(
                "UPDATE holoframes SET x = ?2, y = ?3 WHERE item_id = ?1",
                (item, x, y),
            )?,
            HoloFrameNode::Plugin(plugin) => transaction.execute(
                "INSERT INTO holoframe_plugins (item_id, plugin, position, x, y) VALUES (?1, ?2, ?3, ?4, ?5)",
                (item, plugin, position, x, y),
            )?,
            HoloFrameNode::Vizlet(vizlet) => transaction.execute(
                "INSERT INTO holoframe_vizlets (item_id, vizlet, position, x, y) \
                 SELECT ?1, id, ?3, ?4, ?5 FROM items WHERE id = ?2",
                (item, vizlet.to_string(), position, x, y),
            )?,
        };
    }
    Ok(())
}

/// Puts `png` in place of the picture on an item's card. One that is not saved gets none.
pub(super) fn picture(transaction: &Transaction<'_>, id: ItemId, png: &[u8]) -> Written {
    transaction.execute(
        "INSERT OR REPLACE INTO pictures (item_id, png) SELECT id, ?2 FROM items WHERE id = ?1",
        (id.to_string(), png),
    )?;
    Ok(())
}

/// Which section of the database an item is in.
#[derive(Clone, Copy)]
pub(super) enum InSection {
    /// The user's Vizlets and HoloFrames.
    Mine,
    /// The User Library.
    Library,
    /// What comes with StarVizion.
    Template,
}

/// Puts `templates`, which are the set `number`, in place of those there. Nothing of the user's is touched.
pub(super) fn templates(
    transaction: &Transaction<'_>,
    number: u32,
    templates: &[Template],
) -> Written {
    transaction.execute("DELETE FROM items WHERE section = 'template'", [])?;
    for Template { saved, description } in templates {
        write_saved(transaction, InSection::Template, saved, &Unread::new())?;
        transaction.execute(
            "UPDATE items SET description = ?2 WHERE id = ?1",
            (saved.id().to_string(), description),
        )?;
    }
    transaction.execute("UPDATE about SET templates = ?1", [number])?;
    Ok(())
}

/// Puts `saved` in place of the thing in the User Library as it was.
pub(super) fn saved(transaction: &Transaction<'_>, saved: &Saved, unread: &Unread) -> Written {
    write_saved(transaction, InSection::Library, saved, unread)
}

fn write_saved(
    transaction: &Transaction<'_>,
    section: InSection,
    saved: &Saved,
    unread: &Unread,
) -> Written {
    let unread_of_it = unread.get(&saved.id());
    match saved {
        Saved::Vizlet(whole) => vizlet(transaction, section, whole, unread_of_it),
        Saved::HoloFrame(whole) => whole_holoframe(transaction, section, whole, unread),
        Saved::Cortex(cortex) => saved_cortex(transaction, section, cortex, unread_of_it),
        Saved::Part(part) => saved_part(transaction, section, part),
    }
}

/// A HoloFrame with Vizlets of its own. Which those are never changes.
fn whole_holoframe(
    transaction: &Transaction<'_>,
    section: InSection,
    whole: &WholeHoloFrame,
    unread: &Unread,
) -> Written {
    // WHY: twice. Its Vizlets need it to be inside of, and it needs them to have them in it.
    holoframe(transaction, section, &whole.holoframe)?;
    for of_its_own in &whole.vizlets {
        let vizlet = &of_its_own.vizlet;
        let item = &vizlet.id().to_string();
        let kind = (section, SavedKind::Vizlet.word());
        item_row(transaction, item, kind, item, &vizlet.created().to_string())?;
        transaction.execute(
            "UPDATE items SET inside = ?2, name_inside = ?3 WHERE id = ?1",
            (item, whole.holoframe.id().to_string(), &vizlet.name),
        )?;
        let unread = unread.get(&vizlet.id().into());
        all_of_vizlet(transaction, item, of_its_own, unread)?;
    }
    holoframe(transaction, section, &whole.holoframe)
}

/// A saved Cortex is an item with its nodes and one Cortex.
fn saved_cortex(
    transaction: &Transaction<'_>,
    section: InSection,
    cortex: &SavedCortex,
    unread: Option<&HashSet<u32>>,
) -> Written {
    let (item, whole) = (&cortex.id.to_string(), &cortex.whole);
    let kind = (section, SavedKind::Cortex.word());
    item_row(transaction, item, kind, &whole.cortex().name, &super::now())?;
    let parts = whole.parts();
    graph_rows(
        transaction,
        item,
        whole.graph(),
        unread,
        |kind| match kind {
            NodeKind::Device(_) | NodeKind::Plugin(_) => None,
            NodeKind::Synapse(id) => parts.synapse(*id).map(PartRef::Synapse),
            NodeKind::Engram(id) => parts.engram(*id).map(PartRef::Engram),
            NodeKind::Kinesis(id) => parts.kinesis(*id).map(PartRef::Kinesis),
            NodeKind::Glia(id) => parts.glia(*id).map(PartRef::Glia),
        },
    )
}

/// A saved part is an item with one node.
fn saved_part(transaction: &Transaction<'_>, section: InSection, part: &Part) -> Written {
    let item = &part.id().to_string();
    item_row(
        transaction,
        item,
        (section, part.kind().word()),
        part.name(),
        &super::now(),
    )?;
    remove_nodes(transaction, item, &[])?;
    let place = Place {
        transaction,
        item,
        node: SAVED_NODE,
    };
    let node = Node {
        id: NodeId(SAVED_NODE),
        kind: part.node_kind(),
        position: GraphPosition::default(),
        size: GraphSize::default(),
        rows_view: RowsView::All,
        folded: BTreeSet::new(),
    };
    place.part(&node, InGraph::default(), PartRef::of(part))
}

/// Puts `whole` in place of the Vizlet as it was. The nodes in `unread` are not in `whole`,
/// because they could not be read: they keep their rows and their wires.
pub(super) fn vizlet(
    transaction: &Transaction<'_>,
    section: InSection,
    whole: &WholeVizlet,
    unread: Option<&HashSet<u32>>,
) -> Written {
    let vizlet = &whole.vizlet;
    let item = &vizlet.id().to_string();
    let created = vizlet.created().to_string();
    let kind = (section, SavedKind::Vizlet.word());
    item_row(transaction, item, kind, &vizlet.name, &created)?;
    all_of_vizlet(transaction, item, whole, unread)
}

/// The part of [`vizlet`] that hangs on its item.
fn all_of_vizlet(
    transaction: &Transaction<'_>,
    item: &str,
    whole: &WholeVizlet,
    unread: Option<&HashSet<u32>>,
) -> Written {
    let vizlet = &whole.vizlet;
    vizlet_rows(transaction, item, vizlet)?;
    window_row(transaction, item, vizlet)?;
    graph_rows(
        transaction,
        item,
        &vizlet.graph,
        unread,
        |kind| match kind {
            NodeKind::Device(_) | NodeKind::Plugin(_) => None,
            NodeKind::Synapse(id) => {
                let mut all = whole.synapses.iter();
                all.find(|part| part.id() == *id).map(PartRef::Synapse)
            }
            NodeKind::Engram(id) => {
                let mut all = whole.engrams.iter();
                all.find(|part| part.id() == *id).map(PartRef::Engram)
            }
            NodeKind::Kinesis(id) => {
                let mut all = whole.kineses.iter();
                all.find(|part| part.id() == *id).map(PartRef::Kinesis)
            }
            NodeKind::Glia(id) => {
                let mut all = whole.glias.iter();
                all.find(|part| part.id() == *id).map(PartRef::Glia)
            }
        },
    )
}

/// Puts `graph` in place of the nodes `item` had, with all that hangs on them, but for those in `unread`.
/// `part_of` gives what a node refers to; nothing for a device or a plugin, which are all in the graph.
fn graph_rows<'a>(
    transaction: &Transaction<'_>,
    item: &str,
    graph: &'a Graph,
    unread: Option<&HashSet<u32>>,
    part_of: impl Fn(&NodeKind) -> Option<PartRef<'a>>,
) -> Written {
    let kept = unread.map_or_else(Vec::new, |unread| unread.iter().copied().collect());
    let kept_wires = remove_nodes(transaction, item, &kept)?;
    replacements(transaction, item, graph)?;
    for cortex in graph.cortexes() {
        transaction
            .prepare_cached(
                "INSERT INTO cortexes (item_id, number, name, is_open, x, y, width, height) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?
            .execute(params![
                item,
                cortex.id.0,
                cortex.name,
                cortex.open,
                cortex.closed_position.x,
                cortex.closed_position.y,
                cortex.size.width,
                cortex.size.height,
            ])?;
    }
    for node in graph.nodes() {
        node_rows(transaction, item, (graph, node), part_of(&node.kind))?;
    }
    wires(transaction, item, graph, &kept_wires)
}

/// The devices others took the place of, each with its Signals and what does their job now.
fn replacements(transaction: &Transaction<'_>, item: &str, graph: &Graph) -> Written {
    transaction.execute("DELETE FROM replaced_devices WHERE item_id = ?1", [item])?;
    for replacement in &graph.replacements {
        for (position, former) in replacement.devices().iter().enumerate() {
            let device = &former.device;
            transaction
                .prepare_cached(
                    "INSERT INTO replaced_devices \
                     (item_id, replacement, position, vendor_id, product_id, serial, path, model, \
                      name, axes, buttons) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                )?
                .execute(params![
                    item,
                    replacement.id.0,
                    position,
                    device.vendor_id(),
                    device.product_id(),
                    device.serial(),
                    device.path(),
                    former.model,
                    former.name,
                    former.axes,
                    former.buttons,
                ])?;
            for signal in &former.signals {
                transaction
                    .prepare_cached(
                        "INSERT INTO replaced_signals \
                         (item_id, replacement, position, signal, kind, number, name, now) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    )?
                    .execute(params![
                        item,
                        replacement.id.0,
                        position,
                        signal.id.0,
                        signal.kind.word(),
                        signal.number,
                        signal.name,
                        signal.now,
                    ])?;
            }
        }
    }
    Ok(())
}

fn item_row(
    transaction: &Transaction<'_>,
    item: &str,
    (section, kind): (InSection, &str),
    name: &str,
    created: &str,
) -> Written {
    let section = match section {
        InSection::Mine => "mine",
        InSection::Library => "library",
        InSection::Template => "template",
    };
    transaction.execute(
        "INSERT INTO items (id, section, kind, name, created_at, changed_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, changed_at = excluded.changed_at",
        params![item, section, kind, name, created, super::now()],
    )?;
    Ok(())
}

fn vizlet_rows(transaction: &Transaction<'_>, item: &str, vizlet: &Vizlet) -> Written {
    let at = vizlet.graph.vizlet_node_position;
    let size = vizlet.graph.vizlet_node_size;
    transaction.execute(
        "INSERT OR REPLACE INTO vizlets \
         (item_id, author, visibility, node_x, node_y, next_node, node_width, node_height) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            item,
            vizlet.author,
            vizlet.show_when.kind.word(),
            at.x,
            at.y,
            vizlet.graph.next_node,
            size.width,
            size.height
        ],
    )?;
    transaction.execute("DELETE FROM vizlet_tags WHERE item_id = ?1", [item])?;
    for (position, tag) in vizlet.tags.iter().enumerate() {
        transaction.execute(
            "INSERT INTO vizlet_tags (item_id, position, tag) VALUES (?1, ?2, ?3)",
            params![item, position, tag],
        )?;
    }
    show_states(transaction, item, &vizlet.show_when)
}

/// The states a Vizlet or a HoloFrame is shown or hidden by.
fn show_states(transaction: &Transaction<'_>, item: &str, when: &ShowWhen) -> Written {
    transaction.execute("DELETE FROM show_states WHERE item_id = ?1", [item])?;
    for (position, PluginState { plugin, state }) in when.states().iter().enumerate() {
        transaction.execute(
            "INSERT INTO show_states (item_id, position, plugin, state) VALUES (?1, ?2, ?3, ?4)",
            params![item, position, plugin, state],
        )?;
    }
    Ok(())
}

fn window_row(transaction: &Transaction<'_>, item: &str, vizlet: &Vizlet) -> Written {
    let window = &vizlet.window;
    let background = match window.capture_background {
        CaptureBackground::Transparent => None,
        CaptureBackground::Solid(colour) => Some(colour.to_string()),
    };
    transaction.execute(
        "INSERT OR REPLACE INTO windows \
         (item_id, x, y, width, height, on_top, click_through, locked, overlay, capture_window, \
          capture_background, open_at_start, outline, transition, transition_seconds) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            item,
            window.position.x,
            window.position.y,
            window.size.width(),
            window.size.height(),
            window.always_on_top,
            window.click_through,
            window.locked,
            window.overlay,
            window.capture_window,
            background,
            window.open_at_start,
            window.outline,
            window.transition.kind.word(),
            window.transition.seconds,
        ],
    )?;
    Ok(())
}

/// A row of `wires`, without its place in the list.
type WireRow = (Option<u32>, String, Option<u32>, u32, String, Option<u32>);

/// Removes every node but `kept`, with all that hangs on them, and every Cortex. Returns the
/// wires of the kept nodes, which go with the nodes at their other ends.
fn remove_nodes(
    transaction: &Transaction<'_>,
    item: &str,
    kept: &[u32],
) -> Result<Vec<WireRow>, rusqlite::Error> {
    let mut wires = Vec::new();
    let mut numbers = transaction.prepare_cached("SELECT number FROM nodes WHERE item_id = ?1")?;
    let numbers: Vec<u32> = numbers
        .query_map([item], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    if !kept.is_empty() {
        let mut rows = transaction.prepare_cached(
            "SELECT from_node, from_port, from_pin, to_node, to_port, to_pin FROM wires \
             WHERE item_id = ?1 ORDER BY position",
        )?;
        let mut rows = rows.query([item])?;
        while let Some(row) = rows.next()? {
            let wire: WireRow = row.try_into()?;
            let from_kept = wire.0.is_some_and(|from| kept.contains(&from));
            if from_kept || kept.contains(&wire.3) {
                wires.push(wire);
            }
        }
    }
    transaction.execute("DELETE FROM wires WHERE item_id = ?1", [item])?;
    transaction.execute("DELETE FROM cortexes WHERE item_id = ?1", [item])?;
    let mut remove =
        transaction.prepare_cached("DELETE FROM nodes WHERE item_id = ?1 AND number = ?2")?;
    for number in numbers.iter().filter(|number| !kept.contains(number)) {
        remove.execute(params![item, number])?;
    }
    Ok(wires)
}

/// Where a node stands besides its place on the graph.
#[derive(Clone, Copy, Default)]
struct InGraph {
    /// Its place in the Vizlet's list of layers.
    layer: Option<usize>,
    /// The id of its Cortex.
    cortex: Option<u32>,
}

/// A [`Part`] that is only looked at. A plugin's is only its node, which is all in the graph.
enum PartRef<'a> {
    Synapse(&'a Synapse),
    Engram(&'a Engram),
    Kinesis(&'a Kinesis),
    Glia(&'a Glia),
    Plugin(&'a PluginNode),
}

impl PartRef<'_> {
    fn of(part: &Part) -> PartRef<'_> {
        match part {
            Part::Synapse(synapse) => PartRef::Synapse(synapse),
            Part::Engram(engram) => PartRef::Engram(engram),
            Part::Kinesis(kinesis) => PartRef::Kinesis(kinesis),
            Part::Glia(glia) => PartRef::Glia(glia),
            Part::Plugin(plugin) => PartRef::Plugin(&plugin.node),
        }
    }
}

fn node_rows(
    transaction: &Transaction<'_>,
    item: &str,
    (graph, node): (&Graph, &Node),
    part: Option<PartRef<'_>>,
) -> Written {
    let place = Place {
        transaction,
        item,
        node: node.id.0,
    };
    let at = InGraph {
        layer: graph.layers().iter().position(|&layer| layer == node.id),
        cortex: graph.cortex_of(node.id).map(|cortex| cortex.id.0),
    };
    let part = match &node.kind {
        NodeKind::Device(device) => {
            place.node(node, at, "device", None, &device.name)?;
            return place.device(device);
        }
        NodeKind::Plugin(plugin) => Some(PartRef::Plugin(plugin)),
        _ => part,
    };
    let part = part.ok_or_else(|| {
        rusqlite::Error::ToSqlConversionFailure("one of its nodes is not in the library".into())
    })?;
    place.part(node, at, part)
}

impl Place<'_> {
    fn execute(&self, sql: &str, values: impl rusqlite::Params) -> Written {
        self.transaction.prepare_cached(sql)?.execute(values)?;
        Ok(())
    }

    /// A Synapse, Engram, Kinesis, Glia or plugin's node, with everything in it.
    fn part(&self, node: &Node, at: InGraph, part: PartRef<'_>) -> Written {
        match part {
            PartRef::Plugin(plugin) => {
                self.node(node, at, "plugin", None, &plugin.name)?;
                self.plugin(plugin)
            }
            PartRef::Synapse(synapse) => {
                let id = Some(synapse.id().to_string());
                self.node(node, at, "synapse", id, &synapse.name)?;
                self.synapse(synapse)
            }
            PartRef::Engram(engram) => {
                let id = Some(engram.id().to_string());
                self.node(node, at, "engram", id, &engram.name)?;
                self.engram(engram)
            }
            PartRef::Kinesis(kinesis) => {
                let id = Some(kinesis.id().to_string());
                self.node(node, at, "kinesis", id, &kinesis.name)?;
                self.kinesis(kinesis)
            }
            PartRef::Glia(glia) => {
                let id = Some(glia.id().to_string());
                self.node(node, at, "glia", id, &glia.name)?;
                self.glia(glia)
            }
        }
    }

    fn node(
        &self,
        node: &Node,
        at: InGraph,
        kind: &str,
        part: Option<String>,
        name: &str,
    ) -> Written {
        self.execute(
            "INSERT INTO nodes \
             (item_id, number, kind, part_id, name, x, y, width, height, rows_view, layer, cortex) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                self.item,
                self.node,
                kind,
                part,
                name,
                node.position.x,
                node.position.y,
                node.size.width,
                node.size.height,
                node.rows_view.word(),
                at.layer,
                at.cortex,
            ],
        )?;
        for section in &node.folded {
            self.execute(
                "INSERT INTO folded_sections (item_id, node, section) VALUES (?1, ?2, ?3)",
                params![self.item, self.node, section.word()],
            )?;
        }
        Ok(())
    }

    fn device(&self, node: &DeviceNode) -> Written {
        let device = &node.device;
        self.execute(
            "INSERT INTO device_nodes \
             (item_id, node, vendor_id, product_id, serial, path, model, axes, buttons, \
              in_use_only, replacement) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                self.item,
                self.node,
                device.vendor_id(),
                device.product_id(),
                device.serial(),
                device.path(),
                node.model,
                node.axes,
                node.buttons,
                node.in_use_only,
                node.replacement.map(|replacement| replacement.0),
            ],
        )?;
        for signal in &node.signals {
            self.execute(
                "INSERT INTO device_node_signals (item_id, node, kind, number, name) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    self.item,
                    self.node,
                    signal.kind.word(),
                    signal.number,
                    signal.name
                ],
            )?;
        }
        for group in &node.open_groups {
            self.execute(
                "INSERT INTO open_button_groups (item_id, node, button_group) VALUES (?1, ?2, ?3)",
                params![self.item, self.node, group],
            )?;
        }
        Ok(())
    }

    fn plugin(&self, node: &PluginNode) -> Written {
        self.execute(
            "INSERT INTO plugin_nodes (item_id, node, plugin) VALUES (?1, ?2, ?3)",
            params![self.item, self.node, node.plugin],
        )?;
        let numbered = node.numbers.keys();
        let items: std::collections::BTreeSet<&String> =
            node.in_synapse.iter().chain(numbered).collect();
        for item in items {
            self.execute(
                "INSERT INTO plugin_node_items (item_id, node, item, in_synapse, number) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    self.item,
                    self.node,
                    item,
                    node.is_on(item),
                    node.numbers.get(item).map(|number| number.get())
                ],
            )?;
        }
        for group in &node.folded {
            self.execute(
                "INSERT INTO folded_plugin_groups (item_id, node, plugin_group) VALUES (?1, ?2, ?3)",
                params![self.item, self.node, group],
            )?;
        }
        for (id, item) in node.triggers() {
            self.execute(
                "INSERT INTO plugin_triggers (item_id, node, position, item) VALUES (?1, ?2, ?3, ?4)",
                params![self.item, self.node, id.0, item],
            )?;
        }
        for (item, pick) in &node.picks_off {
            self.execute(
                "INSERT INTO plugin_picks_off (item_id, node, item, pick) VALUES (?1, ?2, ?3, ?4)",
                params![self.item, self.node, item, pick],
            )?;
        }
        Ok(())
    }

    fn synapse(&self, synapse: &Synapse) -> Written {
        let (item, node) = (self.item, self.node);
        let area = &synapse.area;
        self.execute(
            "INSERT INTO synapses (item_id, node, next_pin, copies_on, copies_text, width, \
             width_units, height, height_units, x, x_units, y, y_units, anchor_x, anchor_y) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                item,
                node,
                synapse.next_pin,
                synapse.copies.on,
                synapse.copies.text,
                area.width.value,
                area.width.units.word(),
                area.height.value,
                area.height.units.word(),
                area.x.value,
                area.x.units.word(),
                area.y.value,
                area.y.units.word(),
                area.anchor.x,
                area.anchor.y
            ],
        )?;
        for (at, input) in synapse.inputs().iter().enumerate() {
            self.execute(
                "INSERT INTO synapse_inputs \
                 (item_id, node, position, pin, name, value_type, unwired_value) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    item,
                    node,
                    at,
                    input.id().0,
                    input.name,
                    input.value_type.word(),
                    input.default
                ],
            )?;
        }
        for (at, pin) in synapse.objects().iter().enumerate() {
            self.execute(
                "INSERT INTO synapse_objects (item_id, node, position, pin) \
                 VALUES (?1, ?2, ?3, ?4)",
                params![item, node, at, pin.0],
            )?;
        }
        for (at, local) in synapse.locals.iter().enumerate() {
            self.execute(
                "INSERT INTO synapse_locals (item_id, node, position, name, formula) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![item, node, at, local.name, local.expression],
            )?;
        }
        self.synapse_properties(synapse)
    }

    /// The formula of every property the Synapse drives, and what is plugged onto its rows.
    fn synapse_properties(&self, synapse: &Synapse) -> Written {
        let slots = &synapse.slots;
        let fields = [(FIELD_COLOUR, &slots.color), (FIELD_TEXT, &slots.text)];
        let fields = fields
            .into_iter()
            .filter_map(|(name, formula)| Some((name, formula.as_deref()?)));
        let settings = slots
            .settings
            .iter()
            .map(|slot| (slot.name.as_str(), slot.formula.as_str()));
        for (at, (property, formula)) in fields.chain(settings).enumerate() {
            self.execute(
                "INSERT INTO synapse_formulas (item_id, node, position, property, formula) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![self.item, self.node, at, property, formula],
            )?;
        }
        for (at, row) in slots.rows.iter().enumerate() {
            self.execute(
                "INSERT INTO synapse_rows (item_id, node, position, property, pin, inverted) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    self.item,
                    self.node,
                    at,
                    row.field,
                    row.input.0,
                    row.inverted
                ],
            )?;
        }
        Ok(())
    }

    fn engram(&self, engram: &Engram) -> Written {
        let (item, node) = (self.item, self.node);
        let look = &engram.look;
        let line = match engram.shape() {
            Shape::Line(line) => Some(line),
            _ => None,
        };
        let grid = match engram.shape() {
            Shape::Grid(grid) => Some(grid),
            _ => None,
        };
        let text = engram.shape().text();
        let lock = engram.size_lock();
        let proportion = lock.and_then(SizeLock::proportion);
        // WHY: a Text canvas has no words of its own (D68).
        let words = match engram.shape() {
            Shape::TextBox(text) => Some(&text.content),
            _ => None,
        };
        self.execute(
            "INSERT INTO engrams \
             (item_id, node, shape, preset, fill, \
              outline_thickness, colour, shown, end_caps, text, font, alignment, grows, fill_alpha, outline, \
              outline_colour, outline_alpha, formula, outline_align, outline_style, dash_spacing, \
              sizes_locked, locked_width, locked_height, following_size, grid_style, grid_size, \
              sound_file, direction) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, \
              ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29)",
            params![
                item,
                node,
                words::of_shape(engram.shape()),
                // WHY: a custom shape made from a preset keeps that preset's name in this column, so
                // the layout of the database stays as it is (Refactor 23b).
                engram.made_from().unwrap_or(engram.preset()),
                look.fill,
                look.outline_thickness,
                look.color.to_string(),
                look.shown,
                line.map(|line| line.end_caps.word()),
                words,
                text.and_then(|text| text.font_family.as_ref()),
                text.map(|text| text.alignment.word()),
                text.map(|text| text.grows.word()),
                look.fill_alpha,
                look.outline,
                look.outline_color.map(|colour| colour.to_string()),
                look.outline_alpha,
                engram.custom_formula(),
                look.outline_align.word(),
                look.outline_style.word(),
                look.dash_spacing,
                lock.is_some(),
                proportion.map(|[width, _]| width),
                proportion.map(|[_, height]| height),
                engram.follower().map(Size::name),
                grid.map(|grid| grid.style.word()),
                grid.map(|grid| grid.size.word()),
                engram.sound_file().map(SoundFile::name),
                text.map(|text| text.direction.word()),
            ],
        )?;
        for (position, setting) in engram.settings().iter().enumerate() {
            let (number, is_on) = match setting.value() {
                SettingValue::Number(number) => (Some(number), None),
                SettingValue::OnOff(is_on) => (None, Some(is_on)),
            };
            self.execute(
                "INSERT INTO engram_settings \
                 (item_id, node, name, number, is_on, formula, position) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    item,
                    node,
                    setting.name(),
                    number,
                    is_on,
                    setting.formula(),
                    position
                ],
            )?;
        }
        for property in engram.properties_in_synapse() {
            self.execute(
                "INSERT INTO engram_in_synapse (item_id, node, property) VALUES (?1, ?2, ?3)",
                params![item, node, property],
            )?;
        }
        self.engram_lists(engram)
    }

    fn kinesis(&self, kinesis: &Kinesis) -> Written {
        self.execute(
            "INSERT INTO kineses \
             (item_id, node, x_units, y_units, position_x, position_y, rotation, scale_x, scale_y, \
              pivot_x, pivot_y, typewriter, fade_in, wave, wave_speed, slide_in, slide_from, shake, \
              scroll_long, leave_same_way) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, \
                     ?17, ?18, ?19, ?20)",
            params![
                self.item,
                self.node,
                kinesis.x_units.word(),
                kinesis.y_units.word(),
                kinesis.position_x,
                kinesis.position_y,
                kinesis.rotation,
                kinesis.scale_x,
                kinesis.scale_y,
                kinesis.pivot_x,
                kinesis.pivot_y,
                kinesis.typewriter,
                kinesis.fade_in,
                kinesis.wave,
                kinesis.wave_speed,
                kinesis.slide_in,
                kinesis.slide_from.word(),
                kinesis.shake,
                kinesis.scroll_long,
                kinesis.leave_same_way,
            ],
        )?;
        for property in kinesis.properties_in_synapse() {
            self.execute(
                "INSERT INTO kinesis_in_synapse (item_id, node, property) VALUES (?1, ?2, ?3)",
                params![self.item, self.node, property],
            )?;
        }
        Ok(())
    }

    fn glia(&self, glia: &Glia) -> Written {
        let gradient = &glia.gradient;
        self.execute(
            "INSERT INTO glias \
             (item_id, node, opacity, shadow_alpha, shadow_x, shadow_y, shadow_colour, \
              gradient_amount, gradient_kind, gradient_angle, gradient_start, gradient_end, \
              outer_glow, outer_glow_colour, outer_glow_size, edge_fade, inner_glow, inner_glow_colour, \
              inner_glow_size, shadow_blur, blur, blend_mode, tint_amount, tint_colour, \
              pulse_amount, pulse_speed, flicker, gradient_over) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, \
                     ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28)",
            params![
                self.item,
                self.node,
                glia.opacity,
                glia.shadow_alpha,
                glia.shadow_x,
                glia.shadow_y,
                glia.shadow_colour.to_string(),
                gradient.amount,
                gradient.kind.word(),
                gradient.angle,
                gradient.start.to_string(),
                gradient.end.to_string(),
                glia.outer_glow,
                glia.outer_glow_colour.map(|colour| colour.to_string()),
                glia.outer_glow_size,
                glia.edge_fade,
                glia.inner_glow,
                glia.inner_glow_colour.to_string(),
                glia.inner_glow_size,
                glia.shadow_blur,
                glia.blur,
                glia.blend_mode.word(),
                glia.tint_amount,
                glia.tint_colour.to_string(),
                glia.pulse_amount,
                glia.pulse_speed,
                glia.flicker,
                gradient.over.word(),
            ],
        )?;
        for (position, (number, stop)) in gradient.middle.iter().enumerate() {
            self.execute(
                "INSERT INTO glia_gradient_stops (item_id, node, position, number, at, colour) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    self.item,
                    self.node,
                    position,
                    number,
                    stop.position,
                    stop.color.to_string()
                ],
            )?;
        }
        for property in glia.properties_in_synapse() {
            self.execute(
                "INSERT INTO glia_in_synapse (item_id, node, property) VALUES (?1, ?2, ?3)",
                params![self.item, self.node, property],
            )?;
        }
        Ok(())
    }

    /// The points of a Line or a Path.
    fn engram_lists(&self, engram: &Engram) -> Written {
        for (at, point) in engram.points().iter().enumerate() {
            // WHY: a Line's points have none.
            let join = engram.joins().get(at).copied().unwrap_or_default();
            self.execute(
                "INSERT INTO engram_points \
                 (item_id, node, position, x, y, x_formula, y_formula, bend, after_break) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    self.item,
                    self.node,
                    at,
                    point.x.value(),
                    point.y.value(),
                    point.x.formula(),
                    point.y.formula(),
                    join.bend,
                    join.after_break,
                ],
            )?;
        }
        Ok(())
    }
}

/// The wires of `graph`, then the `kept` ones whose two nodes are both still there.
fn wires(transaction: &Transaction<'_>, item: &str, graph: &Graph, kept: &[WireRow]) -> Written {
    let of_graph = graph.wires().iter().map(|wire| {
        let (from_port, from_pin) = port(wire.from);
        let (to_port, to_pin) = port(wire.to);
        (
            Some(wire.from.node.0),
            from_port.to_owned(),
            from_pin,
            wire.to.node.0,
            to_port.to_owned(),
            to_pin,
        )
    });
    let mut insert = transaction.prepare_cached(
        "INSERT INTO wires \
         (item_id, position, from_node, from_port, from_pin, to_node, to_port, to_pin) \
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8 \
         WHERE (?3 IS NULL OR EXISTS (SELECT 1 FROM nodes WHERE item_id = ?1 AND number = ?3)) \
         AND EXISTS (SELECT 1 FROM nodes WHERE item_id = ?1 AND number = ?6)",
    )?;
    for (position, wire) in of_graph.chain(kept.iter().cloned()).enumerate() {
        let (from, from_port, from_pin, to, to_port, to_pin) = wire;
        insert.execute(params![
            item, position, from, from_port, from_pin, to, to_port, to_pin
        ])?;
    }
    Ok(())
}

pub(super) const FIXED: &str = "fixed";
pub(super) const PIN: &str = "pin";
/// A Synapse's Kinesis input.
pub(super) const KINESIS: &str = "kinesis";
/// A Synapse's Glia input.
pub(super) const GLIA: &str = "glia";
/// A Synapse's plugins.
pub(super) const PLUGIN: &str = "plugin";
/// An old Signal, its id as the pin.
pub(super) const OLD_SIGNAL: &str = "old_signal";
/// A plugin's trigger, its id as the pin.
pub(super) const TRIGGER: &str = "trigger";

fn port(end: Endpoint) -> (&'static str, Option<u32>) {
    match end.port {
        Port::Fixed => (FIXED, None),
        Port::Kinesis => (KINESIS, None),
        Port::Glia => (GLIA, None),
        Port::Plugin => (PLUGIN, None),
        Port::Pin(pin) => (PIN, Some(pin.0)),
        Port::Signal(kind, number) => (kind.word(), Some(number.get().into())),
        Port::Old(signal) => (OLD_SIGNAL, Some(signal.0)),
        Port::Trigger(trigger) => (TRIGGER, Some(trigger.0)),
    }
}
