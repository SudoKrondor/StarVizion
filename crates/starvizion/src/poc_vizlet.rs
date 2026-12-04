//! The proof-of-concept Vizlet's one layer (`docs/build-plan/README.md`, Proof of concept): its
//! primitive, its inputs bound straight to Signals, and its properties as StarCalc fields, compiled
//! on every edit and evaluated against the current Signal values and window size. Nothing is saved.
//! Plain data, so it is tested without a window. The graph editor and live evaluation slices
//! replace it.

use eframe::egui::{Color32, Pos2, TextureId, Vec2};
use starvizion_input::{SignalKind, SignalValue};
use starvizion_render::{BarOrigin, Layer, Primitive};
use starvizion_starcalc::{
    Color, CompileError, CompiledExpr, Context, EvalError, Expect, Frame, NameError, Value,
    ValueType, compile,
};

use crate::signals_panel::DraggedSignal;

/// The primitives the proof of concept offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrimitiveKind {
    #[default]
    Dot,
    Bar,
    Bitmap,
}

impl PrimitiveKind {
    pub const ALL: [PrimitiveKind; 3] = [Self::Dot, Self::Bar, Self::Bitmap];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dot => "Dot",
            Self::Bar => "Bar",
            Self::Bitmap => "Bitmap",
        }
    }

    /// The properties this primitive shows, in the order the panel lists them.
    pub fn properties(self) -> &'static [Property] {
        use Property::*;
        match self {
            Self::Dot => &[X, Y, Radius, Colour, Opacity, Visible],
            Self::Bar => &[
                X, Y, Length, Thickness, Rotation, Fill, Colour, Opacity, Visible,
            ],
            Self::Bitmap => &[X, Y, Size, Rotation, Opacity, Visible],
        }
    }
}

/// A property of the layer, written as a StarCalc expression
/// (`docs/vizlet-and-node-system.md`, Primitives).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Property {
    X,
    Y,
    Radius,
    Length,
    Thickness,
    Size,
    Rotation,
    Fill,
    Colour,
    Opacity,
    Visible,
}

/// Every property, in the order the layer stores their fields.
const PROPERTIES: [Property; 11] = [
    Property::X,
    Property::Y,
    Property::Radius,
    Property::Length,
    Property::Thickness,
    Property::Size,
    Property::Rotation,
    Property::Fill,
    Property::Colour,
    Property::Opacity,
    Property::Visible,
];

impl Property {
    pub fn label(self) -> &'static str {
        match self {
            Self::X => "x",
            Self::Y => "y",
            Self::Radius => "radius",
            Self::Length => "length",
            Self::Thickness => "thickness",
            Self::Size => "size",
            Self::Rotation => "rotation",
            Self::Fill => "fill",
            Self::Colour => "colour",
            Self::Opacity => "opacity",
            Self::Visible => "visible",
        }
    }

    fn index(self) -> usize {
        self as usize
    }

    fn value_type(self) -> ValueType {
        match self {
            Self::Colour => ValueType::Color,
            Self::Visible => ValueType::Boolean,
            _ => ValueType::Number,
        }
    }

    /// The expression a new layer starts with: shapes centred, sized from the shorter side so
    /// they keep their proportions (`docs/vizlet-and-node-system.md`, Node System).
    fn default_source(self) -> &'static str {
        match self {
            Self::X => "centerX",
            Self::Y => "centerY",
            Self::Radius => "min(width, height) * 0.1",
            Self::Length | Self::Size => "min(width, height) * 0.8",
            Self::Thickness => "min(width, height) * 0.08",
            Self::Rotation => "0",
            Self::Fill => "0.5",
            Self::Colour => "#4CC36E",
            Self::Opacity => "1",
            Self::Visible => "true",
        }
    }

    /// The fixed value of a property whose expression has never succeeded (StarCalc, Error
    /// Handling).
    fn fallback(self) -> PropertyValue {
        match self {
            Self::Colour => PropertyValue::Color(Color {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            }),
            Self::Visible => PropertyValue::Boolean(true),
            Self::Opacity => PropertyValue::Number(1.0),
            _ => PropertyValue::Number(0.0),
        }
    }
}

/// A property's evaluated value. No property of the proof of concept is text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PropertyValue {
    Number(f64),
    Boolean(bool),
    Color(Color),
}

/// A named input bound straight to a Signal (the pass-through shortcut, D22).
#[derive(Debug, Clone)]
pub struct Input {
    name: String,
    pub signal: DraggedSignal,
    /// Why the name was refused, if it was; a refused input is left out of the expressions' context.
    name_error: Option<NameError>,
}

impl Input {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn name_error(&self) -> Option<&NameError> {
        self.name_error.as_ref()
    }

    fn value_type(&self) -> ValueType {
        match self.signal.kind {
            SignalKind::Axis => ValueType::Number,
            SignalKind::Button => ValueType::Boolean,
        }
    }
}

/// One property's expression: its text, its compiled form or error, and what it last produced.
#[derive(Debug)]
pub struct PropertyField {
    source: String,
    compiled: Result<CompiledExpr, CompileError>,
    last_good: Option<PropertyValue>,
    runtime_error: Option<EvalError>,
}

impl PropertyField {
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn compile_error(&self) -> Option<&CompileError> {
        self.compiled.as_ref().err()
    }

    /// Why the last evaluation failed, while the property keeps its last good value.
    pub fn runtime_error(&self) -> Option<EvalError> {
        self.runtime_error
    }
}

/// The layer being edited.
#[derive(Debug)]
pub struct PocLayer {
    pub kind: PrimitiveKind,
    pub bar_origin: BarOrigin,
    inputs: Vec<Input>,
    /// One per property, in `PROPERTIES` order.
    fields: Vec<PropertyField>,
    /// The values of the inputs in the context, refilled on each evaluation without allocating.
    input_values: Vec<Value<'static>>,
}

impl Default for PocLayer {
    fn default() -> PocLayer {
        let context = Context::neuronode();
        let fields = PROPERTIES
            .iter()
            .map(|&property| {
                let source = property.default_source().to_owned();
                PropertyField {
                    compiled: compile(&source, &context, Expect::Type(property.value_type())),
                    source,
                    last_good: None,
                    runtime_error: None,
                }
            })
            .collect();
        PocLayer {
            kind: PrimitiveKind::default(),
            bar_origin: BarOrigin::default(),
            inputs: Vec::new(),
            fields,
            input_values: Vec::new(),
        }
    }
}

impl PocLayer {
    pub fn inputs(&self) -> &[Input] {
        &self.inputs
    }

    pub fn field(&self, property: Property) -> &PropertyField {
        &self.fields[property.index()]
    }

    /// The value the layer draws with: the last good one, else the property's fixed default.
    pub fn value(&self, property: Property) -> PropertyValue {
        self.field(property)
            .last_good
            .unwrap_or_else(|| property.fallback())
    }

    /// Adds an input for `signal`, named after it (`axis2`, `button5`) until the user renames it.
    pub fn add_input(&mut self, signal: DraggedSignal) {
        let base = match signal.kind {
            SignalKind::Axis => format!("axis{}", signal.number),
            SignalKind::Button => format!("button{}", signal.number),
        };
        let name = (1..)
            .map(|n| {
                if n == 1 {
                    base.clone()
                } else {
                    format!("{base}_{n}")
                }
            })
            .find(|name| self.inputs.iter().all(|input| input.name != *name))
            .expect("an unbounded range always yields an unused name");
        self.inputs.push(Input {
            name,
            signal,
            name_error: None,
        });
        self.recompile();
    }

    pub fn rename_input(&mut self, index: usize, name: String) {
        self.inputs[index].name = name;
        self.recompile();
    }

    pub fn remove_input(&mut self, index: usize) {
        self.inputs.remove(index);
        self.recompile();
    }

    /// Replaces a property's expression and compiles it at once ("every field is live").
    pub fn set_source(&mut self, property: Property, source: String) {
        let context = self.context();
        let field = &mut self.fields[property.index()];
        field.compiled = compile(&source, &context, Expect::Type(property.value_type()));
        field.source = source;
    }

    /// Evaluates the shown primitive's properties against the inputs' current Signal values and
    /// the window. `signal_value` gives a Signal's value, or `None` when its device was never seen,
    /// in which case the input reads 0 or `false`.
    pub fn evaluate(
        &mut self,
        window: Vec2,
        time: f64,
        delta_time: f64,
        signal_value: impl Fn(&DraggedSignal) -> Option<SignalValue>,
    ) {
        self.input_values.clear();
        let bound = self
            .inputs
            .iter()
            .filter(|input| input.name_error.is_none());
        self.input_values.extend(bound.map(|input| {
            match (input.signal.kind, signal_value(&input.signal)) {
                (_, Some(SignalValue::Axis(value))) => Value::Number(value),
                (_, Some(SignalValue::Button(pressed))) => Value::Boolean(pressed),
                (SignalKind::Axis, None) => Value::Number(0.0),
                (SignalKind::Button, None) => Value::Boolean(false),
            }
        }));
        let frame = Frame {
            inputs: &self.input_values,
            locals: &[],
            width: f64::from(window.x),
            height: f64::from(window.y),
            time,
            delta_time,
            sweep_parameter: None,
        };
        for &property in self.kind.properties() {
            evaluate_field(&mut self.fields[property.index()], &frame);
        }
    }

    /// Whether a shown property reads time, so the layer is evaluated every frame (D22).
    pub fn reads_time(&self) -> bool {
        self.kind.properties().iter().any(|&property| {
            self.field(property)
                .compiled
                .as_ref()
                .is_ok_and(CompiledExpr::reads_time)
        })
    }

    /// What to draw, or `None` when the layer is hidden or a Bitmap has no image yet. `bitmap` is
    /// the loaded image's texture and size.
    pub fn layer(&self, bitmap: Option<(TextureId, Vec2)>) -> Option<Layer> {
        if !self.boolean(Property::Visible) {
            return None;
        }
        let center = Pos2::new(self.number(Property::X), self.number(Property::Y));
        let primitive = match self.kind {
            PrimitiveKind::Dot => Primitive::Dot {
                center,
                radius: self.number(Property::Radius),
                color: self.colour(),
            },
            PrimitiveKind::Bar => Primitive::Bar {
                center,
                length: self.number(Property::Length),
                thickness: self.number(Property::Thickness),
                rotation_degrees: self.number(Property::Rotation),
                fill: self.number(Property::Fill),
                origin: self.bar_origin,
                color: self.colour(),
            },
            PrimitiveKind::Bitmap => {
                let (texture, image_size) = bitmap?;
                Primitive::Bitmap {
                    center,
                    size: self.number(Property::Size),
                    rotation_degrees: self.number(Property::Rotation),
                    texture,
                    image_size,
                }
            }
        };
        Some(Layer {
            primitive,
            opacity: self.number(Property::Opacity),
        })
    }

    /// The expressions' context: the inputs whose names are valid. Records why the others were
    /// refused.
    fn context(&mut self) -> Context {
        let mut context = Context::neuronode();
        for input in &mut self.inputs {
            input.name_error = context.add_input(&input.name, input.value_type()).err();
        }
        context
    }

    fn recompile(&mut self) {
        let context = self.context();
        for (field, property) in self.fields.iter_mut().zip(PROPERTIES) {
            field.compiled = compile(&field.source, &context, Expect::Type(property.value_type()));
        }
    }

    fn number(&self, property: Property) -> f32 {
        match self.value(property) {
            // WHY: StarCalc numbers are finite f64s, but one beyond f32's range would become
            // infinite on the way to egui. No window is a million points across.
            PropertyValue::Number(number) => number.clamp(-1e6, 1e6) as f32,
            other => panic!("{property:?} is compiled as a number, found {other:?}"),
        }
    }

    fn boolean(&self, property: Property) -> bool {
        match self.value(property) {
            PropertyValue::Boolean(value) => value,
            other => panic!("{property:?} is compiled as a boolean, found {other:?}"),
        }
    }

    fn colour(&self) -> Color32 {
        match self.value(Property::Colour) {
            PropertyValue::Color(Color { r, g, b, a }) => {
                Color32::from_rgba_unmultiplied(r, g, b, a)
            }
            other => panic!("colour is compiled as a color, found {other:?}"),
        }
    }
}

/// A failure keeps the last good value (StarCalc, Error Handling).
fn evaluate_field(field: &mut PropertyField, frame: &Frame<'_>) {
    let Ok(compiled) = &field.compiled else {
        field.runtime_error = None;
        return;
    };
    match compiled.evaluate(frame) {
        Ok(value) => {
            field.last_good = Some(match value {
                Value::Number(number) => PropertyValue::Number(number),
                Value::Boolean(value) => PropertyValue::Boolean(value),
                Value::Color(color) => PropertyValue::Color(color),
                Value::Text(_) => unreachable!("no property of the proof of concept is text"),
            });
            field.runtime_error = None;
        }
        Err(error) => field.runtime_error = Some(error),
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU16;

    use super::*;
    use starvizion_model::DeviceIdentity;
    use starvizion_starcalc::CompileErrorKind;

    const WINDOW: Vec2 = Vec2::new(300.0, 100.0);

    fn signal(kind: SignalKind, number: u16) -> DraggedSignal {
        DraggedSignal {
            device: DeviceIdentity::new(0x231d, 0x0200, None, "/dev/input/event5"),
            kind,
            number: NonZeroU16::new(number).unwrap(),
        }
    }

    /// Evaluates with every axis at `axis` and every button at `pressed`.
    fn evaluate(layer: &mut PocLayer, axis: f64, pressed: bool) {
        layer.evaluate(WINDOW, 0.0, 0.0, |signal| {
            Some(match signal.kind {
                SignalKind::Axis => SignalValue::Axis(axis),
                SignalKind::Button => SignalValue::Button(pressed),
            })
        });
    }

    fn dot(layer: &PocLayer) -> (Pos2, f32) {
        match layer.layer(None).map(|layer| layer.primitive) {
            Some(Primitive::Dot { center, radius, .. }) => (center, radius),
            other => panic!("not a dot: {other:?}"),
        }
    }

    #[test]
    fn a_new_layer_is_a_round_dot_centred_in_the_window() {
        let mut layer = PocLayer::default();
        evaluate(&mut layer, 0.0, false);
        assert_eq!(dot(&layer), (Pos2::new(150.0, 50.0), 10.0));
    }

    #[test]
    fn an_axis_input_moves_the_dot() {
        let mut layer = PocLayer::default();
        layer.add_input(signal(SignalKind::Axis, 2));
        assert_eq!(layer.inputs()[0].name(), "axis2");
        layer.set_source(Property::X, "centerX + axis2 * 100".to_owned());
        evaluate(&mut layer, 0.5, false);
        assert_eq!(dot(&layer).0, Pos2::new(200.0, 50.0));
    }

    #[test]
    fn a_button_input_shows_and_hides_the_layer() {
        let mut layer = PocLayer::default();
        layer.add_input(signal(SignalKind::Button, 3));
        layer.set_source(Property::Visible, "button3".to_owned());
        evaluate(&mut layer, 0.0, false);
        assert_eq!(layer.layer(None), None);
        evaluate(&mut layer, 0.0, true);
        assert!(layer.layer(None).is_some());
    }

    #[test]
    fn a_signal_never_seen_reads_zero_or_false() {
        let mut layer = PocLayer::default();
        layer.add_input(signal(SignalKind::Axis, 1));
        layer.add_input(signal(SignalKind::Button, 1));
        layer.set_source(Property::X, "button1 ? 1 : axis1 + 7".to_owned());
        layer.evaluate(WINDOW, 0.0, 0.0, |_| None);
        assert_eq!(dot(&layer).0.x, 7.0);
    }

    #[test]
    fn default_names_are_made_unique() {
        let mut layer = PocLayer::default();
        for _ in 0..3 {
            layer.add_input(signal(SignalKind::Axis, 2));
        }
        let names: Vec<_> = layer.inputs().iter().map(Input::name).collect();
        assert_eq!(names, ["axis2", "axis2_2", "axis2_3"]);
    }

    #[test]
    fn a_refused_name_is_reported_and_left_out() {
        let mut layer = PocLayer::default();
        layer.add_input(signal(SignalKind::Axis, 1));
        layer.set_source(Property::X, "axis1".to_owned());
        layer.rename_input(0, "width".to_owned());
        assert_eq!(
            layer.inputs()[0].name_error(),
            Some(&NameError::Reserved("width".to_owned()))
        );
        assert_eq!(
            layer
                .field(Property::X)
                .compile_error()
                .map(|e| e.kind().clone()),
            Some(CompileErrorKind::UnknownName("axis1".to_owned()))
        );
        layer.rename_input(0, "wheel".to_owned());
        layer.set_source(Property::X, "wheel".to_owned());
        evaluate(&mut layer, 0.25, false);
        assert_eq!(dot(&layer).0.x, 0.25);
    }

    #[test]
    fn a_typo_keeps_the_last_good_value_until_fixed() {
        let mut layer = PocLayer::default();
        evaluate(&mut layer, 0.0, false);
        layer.set_source(Property::Radius, "min(width, height) *".to_owned());
        evaluate(&mut layer, 0.0, false);
        assert!(layer.field(Property::Radius).compile_error().is_some());
        assert_eq!(dot(&layer).1, 10.0);
        layer.set_source(Property::Radius, "20".to_owned());
        evaluate(&mut layer, 0.0, false);
        assert_eq!(dot(&layer).1, 20.0);
    }

    #[test]
    fn a_runtime_failure_keeps_the_last_good_value() {
        let mut layer = PocLayer::default();
        layer.add_input(signal(SignalKind::Axis, 1));
        layer.set_source(Property::Radius, "10 / axis1".to_owned());
        evaluate(&mut layer, 0.5, false);
        assert_eq!(dot(&layer).1, 20.0);
        evaluate(&mut layer, 0.0, false);
        assert_eq!(
            layer.field(Property::Radius).runtime_error(),
            Some(EvalError::DivisionByZero)
        );
        assert_eq!(dot(&layer).1, 20.0);
    }

    #[test]
    fn a_property_that_never_succeeded_takes_its_fixed_default() {
        let mut layer = PocLayer::default();
        layer.set_source(Property::X, "nope".to_owned());
        layer.set_source(Property::Opacity, "1 / 0".to_owned());
        evaluate(&mut layer, 0.0, false);
        assert_eq!(dot(&layer).0.x, 0.0);
        assert_eq!(layer.layer(None).unwrap().opacity, 1.0);
    }

    #[test]
    fn reports_when_a_shown_property_reads_time() {
        let mut layer = PocLayer::default();
        assert!(!layer.reads_time());
        layer.set_source(Property::Rotation, "time * 90".to_owned());
        assert!(!layer.reads_time(), "a Dot shows no rotation");
        layer.kind = PrimitiveKind::Bar;
        assert!(layer.reads_time());
    }

    #[test]
    fn a_bar_and_a_bitmap_take_their_own_properties() {
        let mut layer = PocLayer {
            kind: PrimitiveKind::Bar,
            bar_origin: BarOrigin::Midpoint,
            ..PocLayer::default()
        };
        layer.set_source(Property::Rotation, "90".to_owned());
        evaluate(&mut layer, 0.0, false);
        let Some(Primitive::Bar {
            length,
            thickness,
            rotation_degrees,
            fill,
            origin,
            ..
        }) = layer.layer(None).map(|layer| layer.primitive)
        else {
            panic!("not a bar");
        };
        assert_eq!(
            (length, thickness, rotation_degrees, fill),
            (80.0, 8.0, 90.0, 0.5)
        );
        assert_eq!(origin, BarOrigin::Midpoint);

        layer.kind = PrimitiveKind::Bitmap;
        evaluate(&mut layer, 0.0, false);
        assert_eq!(layer.layer(None), None, "no image loaded yet");
        let image = (TextureId::Managed(3), Vec2::new(64.0, 32.0));
        let Some(Primitive::Bitmap { size, texture, .. }) =
            layer.layer(Some(image)).map(|layer| layer.primitive)
        else {
            panic!("not a bitmap");
        };
        assert_eq!((size, texture), (80.0, TextureId::Managed(3)));
    }
}
