//! The data model: what the user builds, as plain data, and what the design derives from it.
//!
//! - A [`Synapse`] shapes Signals in StarCalc and, through its [`Slots`], moves and changes the
//!   [`Engram`]s (stored drawings) wired into it (D26).
//! - A [`NeuroNode`] is one of a Vizlet's layers: a blank pane that draws what its Draw pin gets.
//! - A [`Vizlet`] is one window: its settings, and the [`Graph`] holding every node, wire, layer
//!   and group. [`Graph::analyse`] works out the evaluation order, Sensory or Motor, and Live or
//!   Static.
//!
//! - The [`LibraryFolder`] reads every item from its own file at start and writes it back;
//!   [`Autosave`] does the writing on its own thread as things change.
//!
//! StarCalc is stored as text and compiled by the app. This crate knows nothing about rendering
//! or windows, and reads no device: it only stores which device a Signal came from
//! ([`DeviceIdentity`]).

#![forbid(unsafe_code)]

mod analysis;
mod autosave;
mod color;
mod device;
mod engram;
mod files;
mod graph;
mod id;
mod library;
mod neuronode;
mod signal;
mod synapse;
mod vizlet;

pub use analysis::{Analysis, NeuroNodeMode, SynapseKind};
pub use autosave::{Autosave, SaveFailure, SaveStatus};
pub use color::{ColorParseError, Rgba};
pub use device::DeviceIdentity;
pub use engram::{Bar, Engram, FillOrigin, Look, Shape, Text, TextAlignment};
pub use files::{
    FORMAT_VERSION, FileError, FileErrorKind, Item, ItemId, LibraryFolder, LoadProblem,
    OpenedLibrary,
};
pub use graph::{
    DanglingReference, Endpoint, Graph, GraphError, GraphPosition, Group, Node, NodeId, NodeKind,
    PinType, Port, Wire,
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
