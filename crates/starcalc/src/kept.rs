//! Values kept between evaluations: a Synapse's locals, read by the expressions below them, its
//! outputs' last good values and its slots' results for each Engram.
//!
//! [`Value`] borrows its text from the expression or the input it came from, which do not outlive
//! one evaluation, so what is kept owns its text. Storing reuses the text's buffer, so keeping a
//! value allocates only when a text grows longer than any before it.

use crate::color::Color;
use crate::context::ValueType;
use crate::error::EvalError;
use crate::evaluate::{Halt, Value};

/// A [`Value`] that owns its text.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum OwnedValue {
    Number(f64),
    Boolean(bool),
    Color(Color),
    Text(String),
}

impl OwnedValue {
    /// The value a Synapse output takes before its expression first succeeds: the same as an
    /// unwired input's (D29): 0, off, white or empty text.
    pub(crate) fn default_of(value_type: ValueType) -> OwnedValue {
        match value_type {
            ValueType::Number => OwnedValue::Number(0.0),
            ValueType::Boolean => OwnedValue::Boolean(false),
            ValueType::Color => OwnedValue::Color(Color {
                r: u8::MAX,
                g: u8::MAX,
                b: u8::MAX,
                a: u8::MAX,
            }),
            ValueType::Text => OwnedValue::Text(String::new()),
        }
    }

    pub(crate) fn as_value(&self) -> Value<'_> {
        match self {
            OwnedValue::Number(number) => Value::Number(*number),
            OwnedValue::Boolean(value) => Value::Boolean(*value),
            OwnedValue::Color(color) => Value::Color(*color),
            OwnedValue::Text(text) => Value::Text(text),
        }
    }

    /// Replaces the value with `value`, reusing the text's buffer, and says whether it changed.
    pub(crate) fn store(&mut self, value: Value<'_>) -> bool {
        if self.as_value() == value {
            return false;
        }
        match (&mut *self, value) {
            (OwnedValue::Text(text), Value::Text(new)) => {
                text.clear();
                text.push_str(new);
            }
            (owned, value) => *owned = OwnedValue::from(value),
        }
        true
    }
}

impl From<Value<'_>> for OwnedValue {
    fn from(value: Value<'_>) -> OwnedValue {
        match value {
            Value::Number(number) => OwnedValue::Number(number),
            Value::Boolean(value) => OwnedValue::Boolean(value),
            Value::Color(color) => OwnedValue::Color(color),
            Value::Text(text) => OwnedValue::Text(text.to_owned()),
        }
    }
}

/// An expression's kept value and whether its latest evaluation failed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Kept {
    /// A local's latest value, or an output's last good one (its default until it succeeds).
    pub(crate) value: OwnedValue,
    /// Why the latest evaluation failed, if it did.
    pub(crate) failure: Option<EvalError>,
}

impl Kept {
    pub(crate) const fn new(value: OwnedValue) -> Kept {
        Kept {
            value,
            failure: None,
        }
    }

    /// The value as an expression reads it: a failed local fails whatever reads it.
    pub(crate) fn read(&self) -> Result<Value<'_>, EvalError> {
        match self.failure {
            Some(_) => Err(EvalError::LocalFailed),
            None => Ok(self.value.as_value()),
        }
    }
}

/// A slot's result for one Engram: its latest value, its last good one while it fails, or the
/// Engram's own value (as a blank slot gives) until it succeeds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KeptSlot {
    /// The slot's value; ignored while `engram_value` is set, its buffer kept for reuse.
    value: OwnedValue,
    /// The Engram keeps its own value.
    engram_value: bool,
    /// Why the latest evaluation failed, if it did.
    pub(crate) failure: Option<EvalError>,
}

impl KeptSlot {
    /// A slot of `value_type` that has not run yet: the Engram keeps its own value.
    pub(crate) fn new(value_type: ValueType) -> KeptSlot {
        KeptSlot {
            value: OwnedValue::default_of(value_type),
            engram_value: true,
            failure: None,
        }
    }

    /// The slot's value, or `None` where the Engram keeps its own.
    pub(crate) fn result(&self) -> Option<Value<'_>> {
        (!self.engram_value).then(|| self.value.as_value())
    }

    /// The value as a line below reads it (D73): one that failed fails what reads it.
    pub(crate) fn read(&self) -> Result<Value<'_>, Halt> {
        match self.failure {
            Some(_) => Err(EvalError::LocalFailed.into()),
            None => self.result().ok_or(Halt::KeepEngramValue),
        }
    }

    /// Keeps `value`, reusing the text's buffer, and says whether the result changed.
    pub(crate) fn store(&mut self, value: Value<'_>) -> bool {
        let stored = self.value.store(value);
        let changed = stored || self.engram_value;
        self.engram_value = false;
        self.failure = None;
        changed
    }

    /// Leaves the Engram its own value, without a failure, and says whether the result changed.
    pub(crate) fn keep_engram_value(&mut self) -> bool {
        let changed = !self.engram_value;
        self.engram_value = true;
        self.failure = None;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storing_reports_a_change_and_reuses_the_text_buffer() {
        let mut kept = OwnedValue::Text(String::with_capacity(16));
        assert!(kept.store(Value::Text("Speed")));
        assert!(!kept.store(Value::Text("Speed")));
        assert!(kept.store(Value::Text("Gear")));
        let OwnedValue::Text(text) = &kept else {
            panic!("{kept:?}")
        };
        assert_eq!((text.as_str(), text.capacity()), ("Gear", 16));
    }

    #[test]
    fn a_slot_reports_a_change_between_its_value_and_the_engrams() {
        let mut slot = KeptSlot::new(ValueType::Number);
        assert_eq!(slot.result(), None);
        assert!(
            slot.store(Value::Number(0.0)),
            "the placeholder is not a result"
        );
        assert!(!slot.store(Value::Number(0.0)));
        assert!(slot.keep_engram_value());
        assert!(!slot.keep_engram_value());
        assert!(slot.store(Value::Number(0.0)));
        assert_eq!(slot.result(), Some(Value::Number(0.0)));
    }

    #[test]
    fn defaults_match_unwired_inputs() {
        assert_eq!(
            OwnedValue::default_of(ValueType::Number).as_value(),
            Value::Number(0.0)
        );
        assert_eq!(
            OwnedValue::default_of(ValueType::Boolean).as_value(),
            Value::Boolean(false)
        );
        assert_eq!(
            OwnedValue::default_of(ValueType::Color).as_value(),
            Value::Color(Color::from_hex("FFFFFF").unwrap())
        );
        assert_eq!(
            OwnedValue::default_of(ValueType::Text).as_value(),
            Value::Text("")
        );
    }
}
