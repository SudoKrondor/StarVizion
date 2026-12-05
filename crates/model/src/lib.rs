//! The data model: what the user builds, as plain data, and what the design derives from it.
//!
//! - A [`Synapse`] shapes Signals in StarCalc and, through its [`Slots`], moves and changes the
//!   [`Engram`]s (stored drawings) wired into it (D26).
//! - A [`NeuroNode`] is one of a Vizlet's layers: a blank pane that draws what its Draw pin gets.
//! - A [`Vizlet`] is one window: its settings, and the [`Graph`] holding every node, wire, layer
//!   and group. [`Graph::analyse`] works out the evaluation order, Sensory or Motor, and Live or
//!   Static.
//!
//! StarCalc is stored as text and compiled by the app. This crate knows nothing about rendering
//! or windows, and reads no device: it only stores which device a Signal came from
//! ([`DeviceIdentity`]).

#![forbid(unsafe_code)]

mod analysis;
mod color;
mod device;
mod engram;
mod graph;
mod id;
mod library;
mod neuronode;
mod signal;
mod synapse;
mod vizlet;

pub use analysis::{Analysis, NeuroNodeMode, SynapseKind};
pub use color::{ColorParseError, Rgba};
pub use device::DeviceIdentity;
pub use engram::{Bar, Engram, FillOrigin, Look, Shape, Text, TextAlignment};
pub use graph::{
    Endpoint, Graph, GraphError, GraphPosition, Group, Node, NodeId, NodeKind, PinType, Port, Wire,
};
pub use id::{EngramId, NeuroNodeId, SynapseId, VizletId};
pub use library::Library;
pub use neuronode::NeuroNode;
pub use signal::{Signal, SignalKind};
pub use synapse::{Local, PinId, Slots, Synapse, SynapsePin, ValueInput, ValueOutput, ValueType};
pub use vizlet::{
    CaptureBackground, GameModeId, ModeVisibility, Vizlet, WindowPosition, WindowSettings,
    WindowSize, WindowSizeError,
};
