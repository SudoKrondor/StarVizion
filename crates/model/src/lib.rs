//! The data model: what the user builds, as plain data, and what the design derives from it.
//!
//! - A [`Synapse`] shapes Signals in StarCalc and, through its [`Slots`], moves and changes the
//!   [`Engram`]s (stored drawings) wired into it (D26). An Engram's shape comes from a [`Preset`]
//!   and has named settings (D33).
//! - A [`PluginNode`] is a plugin's node, such as YouTube's: which of its items a Synapse reads.
//! - A [`Kinesis`] places, turns and resizes the drawings of the Synapses it is plugged into (D69).
//! - A [`Glia`] gives the drawings of the Synapses it is plugged into their effects (D70).
//! - A [`Vizlet`] is one window: its settings, and the [`Graph`] holding every node, wire
//!   and Cortex, and the list of the Synapses and Engrams the Vizlet shows, its layers (D109). [`Graph::analyse`]
//!   works out the evaluation order.
//! - A [`HoloFrame`] is a group of Vizlets turned on and off together, and [`SwitchedOn`] says which of them all
//!   are on (D113).
//!
//! - The [`Database`] holds all of it, and the user's names for devices and Signals; after the
//!   start [`Autosave`] owns it and reads and writes on its own thread. The [`Library`] is what is
//!   in memory: only the Vizlets in use are there in full. The [`UserLibrary`] is what the user
//!   saved to use again, by name.
//!
//! StarCalc is stored as text and compiled by the app. This crate knows nothing about rendering
//! or windows, and reads no device: it only stores which device a Signal came from
//! ([`DeviceIdentity`]).

#![forbid(unsafe_code)]

mod analysis;
mod archive;
mod area;
mod autosave;
mod backup;
mod color;
mod cortex;
mod database;
mod device;
mod device_node;
mod engram;
mod exported;
mod glia;
mod gradient;
mod graph;
mod holoframe;
mod id;
mod kinesis;
mod library;
mod name;
mod naming;
mod plugin_node;
mod point;
mod preset;
mod replacement;
mod show_when;
mod signal;
mod size_lock;
mod sound_file;
mod sound_folder;
mod switched_on;
mod synapse;
mod user_library;
mod vizlet;

pub use analysis::Analysis;
pub use archive::ArchiveError;
pub use area::{
    AREA_PROPERTIES, Anchor, Area, FIELD_SYNAPSE_HEIGHT, FIELD_SYNAPSE_WIDTH, FIELD_SYNAPSE_X,
    FIELD_SYNAPSE_Y, Length,
};
pub use autosave::{Autosave, Delays, Loaded, LoadedPicture, LoadedSaved, SaveStatus};
pub use backup::{
    Backup, BackupContents, BackupKind, Backups, MadeBackup, OpenedBackup, ReadyDatabase,
    TakenHoloFrame, TakenItem,
};
pub use color::{ColorParseError, Rgba};
pub use cortex::{WayIn, WayOut, WholeCortex};
pub use database::{Database, DatabaseError, ReadSaved, ReadVizlet};
pub use device::DeviceIdentity;
pub use device_node::{BUTTONS_IN_A_GROUP, DeviceNode, button_group};
pub use engram::{
    Audio, Custom, EndCaps, Engram, EngramNumber, Grid, GridSize, GridStyle, LIST_PROPERTIES,
    LOOK_PROPERTIES, Line, Look, OutlineAlign, OutlineStyle, Path, Setting, SettingError,
    SettingValue, Shape, ShapeKind, Text, TextAlignment, TextDirection, TextGrowth, ValueNameError,
    list_options,
};
pub use exported::{ImportedItem, ItemFiles, file_name_for};
pub use glia::{
    BlendMode, FIELD_BLEND_MODE, FIELD_BLUR, FIELD_EDGE_FADE, FIELD_FLICKER, FIELD_INNER_GLOW,
    FIELD_INNER_GLOW_COLOUR, FIELD_INNER_GLOW_SIZE, FIELD_OPACITY, FIELD_OUTER_GLOW,
    FIELD_OUTER_GLOW_COLOUR, FIELD_OUTER_GLOW_SIZE, FIELD_PULSE_AMOUNT, FIELD_PULSE_SPEED,
    FIELD_SHADOW_ALPHA, FIELD_SHADOW_BLUR, FIELD_SHADOW_COLOUR, FIELD_SHADOW_X, FIELD_SHADOW_Y,
    FIELD_TINT_AMOUNT, FIELD_TINT_COLOUR, GLIA_GROUPS, Glia, GliaProperty, glia_properties,
    is_glia_property,
};
pub use gradient::{
    FIELD_GRADIENT, FIELD_GRADIENT_AMOUNT, FIELD_GRADIENT_ANGLE, FIELD_GRADIENT_END,
    FIELD_GRADIENT_OVER, FIELD_GRADIENT_START, FIELD_GRADIENT_TYPE, Gradient, GradientKind,
    GradientOver, GradientProperty, GradientStop, StopAt,
};
pub use graph::{
    Cortex, CortexId, Endpoint, Graph, GraphError, GraphPosition, GraphSize, Node, NodeId,
    NodeKind, PinType, Port, RowsView, Section, Wire,
};
pub use holoframe::{HoloFrame, HoloFrameNode, WholeHoloFrame};
pub use id::{EngramId, GliaId, HoloFrameId, ItemId, KinesisId, SynapseId, VizletId};
pub use kinesis::{
    FIELD_FADE_IN, FIELD_PIVOT_X, FIELD_PIVOT_Y, FIELD_POSITION_X, FIELD_POSITION_Y,
    FIELD_ROTATION, FIELD_SCALE_X, FIELD_SCALE_Y, FIELD_SCROLL_LONG, FIELD_SHAKE, FIELD_SLIDE_FROM,
    FIELD_SLIDE_IN, FIELD_TYPEWRITER, FIELD_WAVE, FIELD_WAVE_SPEED, KINESIS_PROPERTIES, Kinesis,
    SlideFrom, Units,
};
pub use library::{Item, Library, VizletSummary, WholeVizlet};
pub use name::{NameError, checked_name, free_name};
pub(crate) use name::{checked_title, numbered};
pub use naming::{DeviceIcon, DeviceNaming, SignalNaming};
pub use plugin_node::{PluginNode, TriggerId};
pub use point::{Coordinate, Join, Point, Renumbered, path_point, point_of_coordinate};
pub use preset::{CUSTOM_PRESET, PRESETS, Preset};
pub use replacement::{FormerDevice, OldSignal, OldSignalId, Replacement, ReplacementId};
pub use show_when::{PluginState, ShowKind, ShowWhen};
pub use signal::{Signal, SignalKind};
pub use size_lock::{Size, SizeLock};
pub use sound_file::{NotAFileName, SoundFile};
pub use sound_folder::{add_sound, remove_unused_sounds};
pub use switched_on::{SwitchedOn, TurnedOnBy};
pub use synapse::{
    Copies, FIELD_CANVAS, FIELD_COLOUR, FIELD_DASH_SPACING, FIELD_DIRECTION, FIELD_END_CAPS,
    FIELD_FILL, FIELD_FILL_ALPHA, FIELD_GRID_SIZE, FIELD_GRID_STYLE, FIELD_LINES_ALIGN,
    FIELD_LINES_GROW, FIELD_OUTLINE, FIELD_OUTLINE_ALIGN, FIELD_OUTLINE_ALPHA,
    FIELD_OUTLINE_COLOUR, FIELD_OUTLINE_ON, FIELD_OUTLINE_STYLE, FIELD_TEXT, FIELD_VISIBLE, Local,
    PinId, RowInput, SettingSlot, Slots, Synapse, SynapsePin, ValueInput, ValueType,
};
pub use user_library::{
    Part, PartCounts, Saved, SavedCortex, SavedKind, SavedPlugin, SavedSummary, Template,
    TemplateSummary, UserLibrary,
};
pub use vizlet::{
    CaptureBackground, Transition, TransitionKind, Vizlet, WindowPosition, WindowSettings,
    WindowSize, WindowSizeError,
};
