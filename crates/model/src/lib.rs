//! The data model: a Vizlet (one overlay window) built from stacked NeuroNodes, and HoloFrames
//! (named groups of Vizlets). Owns the `{Name}-{ID}.vizlet.json` / `.holoframe.json` files.
//! Knows nothing about rendering or VR, and reads no device: it only stores which device a Signal
//! came from ([`DeviceIdentity`]).

#![forbid(unsafe_code)]

mod device;

pub use device::DeviceIdentity;
