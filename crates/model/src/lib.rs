//! The data model: what the user builds, as plain data, and what the design derives from it.
//!
//! - A [`Synapse`] shapes Signals in StarCalc and, through its [`Slots`], moves and changes the
//!   [`Engram`]s (stored drawings) wired into it (D26). An Engram's shape comes from a [`Preset`]
//!   and has named settings (D33).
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
mod name;
mod neuronode;
mod preset;
mod signal;
mod source;
mod synapse;
mod vizlet;

pub use analysis::{Analysis, NeuroNodeMode, SynapseKind};
pub use autosave::{Attempt, Autosave, SaveFailure, SaveStatus};
pub use color::{ColorParseError, Rgba};
pub use device::DeviceIdentity;
pub use engram::{
    Anchor, AnchorError, Anchors, EndCaps, Engram, FILL_SETTING, Gradient, GradientError,
    GradientStop, Line, Look, Paint, Path, Point, Setting, SettingError, SettingValue, Shadow,
    Shape, ShapeKind, Text, TextAlignment, TextGrowth,
};
pub use files::{
    DeleteProblem, FORMAT_VERSION, FileError, FileErrorKind, Item, ItemId, LibraryFolder,
    LoadProblem, OpenedLibrary, file_safe_name,
};
pub use graph::{
    DanglingReference, Endpoint, Graph, GraphError, GraphPosition, GraphSize, Group, Node, NodeId,
    NodeKind, PinType, Port, RowsView, Wire,
};
pub use id::{EngramId, NeuroNodeId, SynapseId, VizletId};
pub use library::Library;
pub use name::{NameError, checked_name, free_name};
pub use neuronode::NeuroNode;
pub use preset::{PRESETS, Preset};
pub use signal::{Signal, SignalKind};
pub use source::{
    DATA_SOURCES, DataSource, HISTORY_LINES, MOST_HISTORY_LINES, MOST_SHOWING_SECONDS,
    SHOWING_SECONDS, SourceField, SourceSignal, YOUTUBE, data_source,
};
pub use synapse::{
    FIELD_COLOUR, FIELD_GLOW, FIELD_OPACITY, FIELD_ROTATION, FIELD_TEXT, FIELD_X, FIELD_Y, Local,
    PinId, RowInput, SettingSlot, Slots, Synapse, SynapsePin, Units, ValueInput, ValueOutput,
    ValueType,
};
pub use vizlet::{
    CaptureBackground, GameModeId, ModeVisibility, Vizlet, WindowPosition, WindowSettings,
    WindowSize, WindowSizeError,
};
