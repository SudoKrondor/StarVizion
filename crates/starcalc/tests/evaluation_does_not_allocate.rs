//! Evaluating a Synapse again and again allocates nothing, whether its parts succeed or fail,
//! remember through `smooth()` and `rising()`, keep text, or run slots for several Engrams, one
//! of them with a gradient and a missing setting (`docs/CODING_STANDARD.md`, Concurrency and the
//! Render Loop).

use starvizion_starcalc::{
    Clock, Color, CompiledSynapse, EngramValue, EvalError, SynapseBuilder, Value, ValueType,
};

fn synapse() -> CompiledSynapse {
    let mut synapse = SynapseBuilder::new();
    for (name, value_type) in [
        ("throttle", ValueType::Number),
        ("zero", ValueType::Number),
        ("fire", ValueType::Boolean),
        ("label", ValueType::Text),
    ] {
        synapse.add_input(name, value_type).unwrap();
    }
    for (name, source) in [
        (
            "angle",
            "clamp(max(throttle, -1, 0.5) * 90 + sin(time), 0, 360)",
        ),
        ("broken", "throttle / zero"),
        ("caption", "fire ? label : \"off\""),
    ] {
        synapse.add_local(name, source).unwrap();
    }
    for (source, value_type) in [
        (
            "fire && caption == \"Speed\" ? lerp(#00FF00, #FF0000, throttle) : rgba(1, 0, 0, 1)",
            ValueType::Color,
        ),
        ("caption", ValueType::Text),
        ("broken * 2", ValueType::Number),
        (
            "smooth(throttle, 5) + (rising(fire) ? smooth(angle, 2) : length(angle, 1))",
            ValueType::Number,
        ),
        ("dark(#FF8800, throttle)", ValueType::Color),
    ] {
        synapse.add_output(source, value_type).unwrap();
    }
    for (name, value_type) in [
        ("X", ValueType::Number),
        ("Width", ValueType::Number),
        ("Colour", ValueType::Color),
        ("Text", ValueType::Text),
    ] {
        synapse.add_engram_field(name, value_type).unwrap();
    }
    for (field, source) in [
        ("X", "smooth(engram.X + throttle, 3)"),
        ("Width", "rising(fire) ? engram.Width : engram.Width / zero"),
        ("Colour", "fire ? dark(engram.Colour, 0.5) : #FF0000"),
        ("Text", "caption"),
    ] {
        synapse.add_slot(field, source).unwrap();
    }
    synapse.build()
}

#[test]
fn repeated_evaluation_does_not_allocate() {
    let synapse = synapse();
    let mut state = synapse.state(2);
    let inputs = [
        Value::Number(0.25),
        Value::Number(0.0),
        Value::Boolean(true),
        Value::Text("Speed"),
    ];
    let clock = Clock {
        time: 1.5,
        delta_time: 1.0 / 144.0,
    };
    let engrams = [
        EngramValue::Value(Value::Number(10.0)),
        EngramValue::Value(Value::Number(40.0)),
        EngramValue::Value(Value::Color(Color {
            r: 0xFF,
            g: 0x88,
            b: 0,
            a: 0xFF,
        })),
        EngramValue::Value(Value::Text("")),
        EngramValue::Value(Value::Number(-10.0)),
        EngramValue::Missing,
        EngramValue::Gradient,
        EngramValue::Missing,
    ];
    // WHY: the first evaluation copies the caption into the state's text buffers; after that the
    // buffers are reused.
    synapse.evaluate(&inputs, &engrams, clock, &mut state);

    let allocations = allocation_counter::measure(|| {
        for _ in 0..1_000 {
            synapse.evaluate(&inputs, &engrams, clock, &mut state);
        }
    });

    assert_eq!(allocations.count_total, 0);
    let quarter_from_green_to_red = Color {
        r: 64,
        g: 191,
        b: 0,
        a: 255,
    };
    assert_eq!(state.output(0), Value::Color(quarter_from_green_to_red));
    assert_eq!(state.output(1), Value::Text("Speed"));
    assert_eq!(state.output_failure(2), Some(EvalError::LocalFailed));
    assert_eq!(state.slot(0, 3), Some(Value::Text("Speed")));
    assert_eq!(state.slot_failure(0, 1), Some(EvalError::DivisionByZero));
    assert_eq!(state.slot_failure(1, 1), None, "the Engram has no Width");
    assert_eq!(state.slot(1, 2), None, "its gradient");
    assert_eq!(state.slot(1, 3), None, "it has no Text");
}
