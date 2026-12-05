//! A connected device's last published values, turning raw readings into Signal changes.
//! Plain data, so the change rules are tested without a device.

use std::num::NonZeroU16;

use tracing::warn;

use crate::signal::{DeviceKey, InputEvent, SignalId, SignalValue};
use starvizion_model::SignalKind;

/// Hat directions in the order their buttons are numbered, with SDL's bit for each.
const HAT_DIRECTIONS: [u8; 4] = [HAT_UP, HAT_RIGHT, HAT_DOWN, HAT_LEFT];
const HAT_UP: u8 = 0x01;
const HAT_RIGHT: u8 = 0x02;
const HAT_DOWN: u8 = 0x04;
const HAT_LEFT: u8 = 0x08;
pub(crate) const BUTTONS_PER_HAT: usize = HAT_DIRECTIONS.len();

/// The raw state a device reports when it is opened.
pub(crate) struct RawState {
    pub axes: Vec<i16>,
    pub buttons: Vec<bool>,
    pub hats: Vec<u8>,
}

pub(crate) struct DeviceState {
    key: DeviceKey,
    axes: Vec<f64>,
    /// The device's own buttons, then [`BUTTONS_PER_HAT`] per hat.
    buttons: Vec<bool>,
    own_button_count: usize,
}

impl DeviceState {
    pub fn new(key: DeviceKey, raw: &RawState) -> DeviceState {
        let mut buttons = raw.buttons.clone();
        buttons.extend(raw.hats.iter().flat_map(|&hat| hat_buttons(hat)));
        DeviceState {
            key,
            axes: raw.axes.iter().map(|&value| axis_value(value)).collect(),
            buttons,
            own_button_count: raw.buttons.len(),
        }
    }

    pub fn axes(&self) -> &[f64] {
        &self.axes
    }

    pub fn buttons(&self) -> &[bool] {
        &self.buttons
    }

    /// `index` counts from 0, as SDL reports it. `None` when the value did not change, or for an
    /// axis the device did not report when it was opened.
    pub fn set_axis(&mut self, index: usize, raw: i16) -> Option<InputEvent> {
        let value = axis_value(raw);
        let Some(stored) = self.axes.get_mut(index) else {
            warn!(key = ?self.key, index, "an axis the device did not report when it was opened");
            return None;
        };
        if *stored == value {
            return None;
        }
        *stored = value;
        Some(self.changed(SignalKind::Axis, index, SignalValue::Axis(value)))
    }

    pub fn set_button(&mut self, index: usize, pressed: bool) -> Option<InputEvent> {
        if index >= self.own_button_count {
            warn!(key = ?self.key, index, "a button the device did not report when it was opened");
            return None;
        }
        self.set_button_at(index, pressed)
    }

    /// One event per direction button that changed: moving from up to up-right changes only right.
    pub fn set_hat(&mut self, hat: usize, raw: u8) -> [Option<InputEvent>; BUTTONS_PER_HAT] {
        let first = self.own_button_count + hat * BUTTONS_PER_HAT;
        let pressed = hat_buttons(raw);
        std::array::from_fn(|direction| self.set_button_at(first + direction, pressed[direction]))
    }

    fn set_button_at(&mut self, index: usize, pressed: bool) -> Option<InputEvent> {
        let Some(stored) = self.buttons.get_mut(index) else {
            warn!(key = ?self.key, index, "a hat the device did not report when it was opened");
            return None;
        };
        if *stored == pressed {
            return None;
        }
        *stored = pressed;
        Some(self.changed(SignalKind::Button, index, SignalValue::Button(pressed)))
    }

    fn changed(&self, kind: SignalKind, index: usize, value: SignalValue) -> InputEvent {
        InputEvent::SignalChanged {
            signal: SignalId {
                device: self.key,
                kind,
                number: signal_number(index),
            },
            value,
        }
    }
}

/// SDL reports every axis as −32768..32767. Each half is scaled on its own, so the ends are
/// exactly −1.0 and 1.0 and the centre is exactly 0.0.
pub(crate) fn axis_value(raw: i16) -> f64 {
    let raw = f64::from(raw);
    if raw < 0.0 {
        raw / 32768.0
    } else {
        raw / 32767.0
    }
}

/// A hat as four direction buttons: up, right, down, left. A diagonal presses two; centred, none.
pub(crate) fn hat_buttons(raw: u8) -> [bool; BUTTONS_PER_HAT] {
    HAT_DIRECTIONS.map(|bit| raw & bit != 0)
}

fn signal_number(index: usize) -> NonZeroU16 {
    u16::try_from(index + 1)
        .ok()
        .and_then(NonZeroU16::new)
        .expect("SDL reports axis, button and hat indices as u8, so a Signal number fits a u16")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> DeviceState {
        // Two axes, two buttons, one hat (buttons 3 to 6).
        let raw = RawState {
            axes: vec![0, 32767],
            buttons: vec![false, true],
            hats: vec![HAT_UP],
        };
        DeviceState::new(DeviceKey::new(7), &raw)
    }

    fn button(number: u16, pressed: bool) -> Option<InputEvent> {
        Some(InputEvent::SignalChanged {
            signal: SignalId {
                device: DeviceKey::new(7),
                kind: SignalKind::Button,
                number: NonZeroU16::new(number).unwrap(),
            },
            value: SignalValue::Button(pressed),
        })
    }

    #[test]
    fn axis_ends_and_centre_are_exact() {
        assert_eq!(axis_value(-32768), -1.0);
        assert_eq!(axis_value(32767), 1.0);
        assert_eq!(axis_value(0), 0.0);
        assert_eq!(axis_value(16384), 16384.0 / 32767.0);
        assert_eq!(axis_value(-16384), -0.5);
    }

    #[test]
    fn hat_directions_and_diagonals() {
        assert_eq!(hat_buttons(0), [false; 4]);
        assert_eq!(hat_buttons(HAT_LEFT), [false, false, false, true]);
        assert_eq!(
            hat_buttons(HAT_RIGHT | HAT_DOWN),
            [false, true, true, false]
        );
    }

    #[test]
    fn opening_lists_values_with_hat_buttons_after_the_device_buttons() {
        let state = state();
        assert_eq!(state.axes(), [0.0, 1.0]);
        assert_eq!(state.buttons(), [false, true, true, false, false, false]);
    }

    #[test]
    fn a_changed_axis_is_published_with_its_number_from_one() {
        let mut state = state();
        let event = state.set_axis(1, -32768);
        let expected = InputEvent::SignalChanged {
            signal: SignalId {
                device: DeviceKey::new(7),
                kind: SignalKind::Axis,
                number: NonZeroU16::new(2).unwrap(),
            },
            value: SignalValue::Axis(-1.0),
        };
        assert_eq!(event, Some(expected));
        assert_eq!(state.axes(), [0.0, -1.0]);
    }

    #[test]
    fn an_unchanged_value_publishes_nothing() {
        let mut state = state();
        assert_eq!(state.set_axis(0, 0), None);
        assert_eq!(state.set_button(1, true), None);
        assert_eq!(state.set_hat(0, HAT_UP), [None, None, None, None]);
    }

    #[test]
    fn a_hat_move_publishes_only_the_directions_that_changed() {
        let mut state = state();
        assert_eq!(
            state.set_hat(0, HAT_UP | HAT_RIGHT),
            [None, button(4, true), None, None]
        );
        assert_eq!(
            state.set_hat(0, 0),
            [button(3, false), button(4, false), None, None]
        );
    }

    #[test]
    fn a_button_beyond_the_device_buttons_is_not_a_hat_button() {
        let mut state = state();
        assert_eq!(state.set_button(2, true), None);
        assert_eq!(state.set_button(0, true), button(1, true));
    }

    #[test]
    fn indices_the_device_did_not_report_are_ignored() {
        let mut state = state();
        assert_eq!(state.set_axis(5, 100), None);
        assert_eq!(state.set_hat(3, HAT_UP), [None, None, None, None]);
    }
}
