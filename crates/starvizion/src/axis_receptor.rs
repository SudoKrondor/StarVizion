//! An axis let go on "drop here to attach" of a Synapse (D112): it gets a receptor at once, the row of a movement
//! that is still free, and the user picks on that row what the axis does. The Kinesis whose rows these are is
//! switched on for it, so nobody has to know of it.

use starvizion_model::{
    Endpoint, FIELD_POSITION_X, FIELD_POSITION_Y, FIELD_ROTATION, Graph, Item, Library, NodeId,
    Synapse, ValueType,
};

use crate::synapse_rows::{self, PropertyRow};

/// What an axis does to the drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Movement {
    LeftRight,
    UpDown,
    Turn,
}

impl Movement {
    /// In the order axes get them.
    pub const ALL: [Movement; 3] = [Movement::LeftRight, Movement::UpDown, Movement::Turn];

    fn on(field: &str) -> Option<Movement> {
        (Movement::ALL.into_iter()).find(|movement| movement.field() == field)
    }

    /// The property of the Kinesis it drives.
    pub fn field(self) -> &'static str {
        match self {
            Movement::LeftRight => FIELD_POSITION_X,
            Movement::UpDown => FIELD_POSITION_Y,
            Movement::Turn => FIELD_ROTATION,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Movement::LeftRight => "Left/right",
            Movement::UpDown => "Up/down",
            Movement::Turn => "Rotation",
        }
    }
}

/// What the axis on `row` of `synapse` does, if that can be picked there: the row is one of a movement, its first
/// Signal is an axis, and its formula is the one StarVizion made.
pub fn movement_of(synapse: &Synapse, row: &PropertyRow) -> Option<Movement> {
    let movement = Movement::on(&row.field)?;
    let first = row.signals.first()?.input;
    let input = synapse.inputs().iter().find(|input| input.id() == first)?;
    let is_axis = input.value_type == ValueType::Number;
    (is_axis && row.can_trade()).then_some(movement)
}

/// The movement an axis let go on the Synapse at `node` gets: the first one with nothing on it.
///
/// # Errors
///
/// Why it gets none: nothing is drawn yet, or each has something on it.
pub fn first_free(graph: &Graph, library: &Library, node: NodeId) -> Result<Movement, String> {
    let synapse = synapse_rows::synapse_at(graph, library, node)?;
    if synapse_rows::engrams_reaching(graph, node, library).is_empty() {
        return Err("drop an Engram on it first, then the axis".to_owned());
    }
    let rows = synapse_rows::rows_at(graph, library, node, &synapse);
    let is_free = |movement: &Movement| {
        let field = movement.field();
        match rows.iter().find(|row| row.field == field) {
            Some(row) => row.signals.is_empty() && row.takes_a_first(),
            None => is_empty(&synapse, field),
        }
    };
    (Movement::ALL.into_iter()).find(is_free).ok_or_else(|| {
        "left/right, up/down and rotation are all in use here: take one off first, or drop the axis on another row"
            .to_owned()
    })
}

/// Plugs the axis at `from`, called `label`, onto the row of `movement` of the Synapse at `node`, which has a
/// Kinesis. Returns everything changed, already in the library.
///
/// # Errors
///
/// Why it was refused; nothing is changed.
pub fn plug(
    graph: &mut Graph,
    library: &mut Library,
    (node, movement): (NodeId, Movement),
    from: Endpoint,
    label: &str,
) -> Result<Vec<Item>, String> {
    with_row(graph, library, (node, movement), |graph, library| {
        let on = (node, movement.field());
        synapse_rows::plug_row(graph, library, on, from, label)
    })
}

/// Why the axis on another movement's row of the Synapse at `node` cannot do `movement` instead, if it cannot.
pub fn refusal(
    graph: &Graph,
    library: &Library,
    node: NodeId,
    movement: Movement,
) -> Option<String> {
    let synapse = synapse_rows::synapse_at(graph, library, node).ok()?;
    let field = movement.field();
    let rows = synapse_rows::rows_at(graph, library, node, &synapse);
    let can = match rows.iter().find(|row| row.field == field) {
        Some(row) => row.can_trade(),
        None => is_empty(&synapse, field),
    };
    (!can).then(|| {
        format!(
            "{} has a formula of your own, which stays as it is",
            synapse_rows::label(field)
        )
    })
}

/// Has the axis that does `now` on the Synapse at `node` do `wanted` instead. What does that already changes places
/// with it. Returns everything changed, already in the library.
///
/// # Errors
///
/// Why it cannot; nothing is changed.
pub fn change(
    graph: &mut Graph,
    library: &mut Library,
    node: NodeId,
    (now, wanted): (Movement, Movement),
) -> Result<Vec<Item>, String> {
    if let Some(reason) = refusal(graph, library, node, wanted) {
        return Err(reason);
    }
    with_row(graph, library, (node, wanted), |graph, library| {
        let mut synapse = synapse_rows::synapse_at(graph, library, node)?;
        let rows = synapse_rows::rows_at(graph, library, node, &synapse);
        let row = |movement: Movement| {
            let mut rows = rows.iter();
            rows.find(|row| row.field == movement.field())
                .ok_or_else(|| format!("{} is gone", movement.label()))
        };
        synapse_rows::trade(&mut synapse, row(now)?, row(wanted)?);
        library.insert_synapse(synapse.clone());
        Ok(synapse)
    })
}

fn is_empty(synapse: &Synapse, field: &str) -> bool {
    synapse.slots.formula(field).is_none() && synapse.slots.row(field).next().is_none()
}

/// Switches on In Synapse what `movement` drives, so that the Synapse at `node` has its row, and does `edit`. The
/// switch goes back if that fails.
fn with_row(
    graph: &mut Graph,
    library: &mut Library,
    (node, movement): (NodeId, Movement),
    edit: impl FnOnce(&mut Graph, &mut Library) -> Result<Synapse, String>,
) -> Result<Vec<Item>, String> {
    let before = synapse_rows::kinesis_on(graph, node, library)
        .ok_or("it needs a Kinesis on the Synapse")?
        .clone();
    let mut kinesis = before.clone();
    kinesis.set_in_synapse(movement.field(), true);
    library.insert_kinesis(kinesis.clone());
    match edit(graph, library) {
        Ok(synapse) => {
            let switched = (kinesis != before).then_some(Item::Kinesis(kinesis));
            Ok(switched
                .into_iter()
                .chain([Item::Synapse(synapse)])
                .collect())
        }
        Err(reason) => {
            library.insert_kinesis(before);
            Err(reason)
        }
    }
}
