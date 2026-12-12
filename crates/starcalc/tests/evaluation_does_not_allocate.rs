//! Evaluating a Synapse again and again allocates nothing, whether its parts succeed or fail,
//! remember through `smooth()` and `rising()`, or keep text (`docs/CODING_STANDARD.md`,
//! Concurrency and the Render Loop).

use starvizion_starcalc::{
    Clock, Color, CompiledSynapse, EvalError, SynapseBuilder, Value, ValueType,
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
    synapse.build()
}

#[test]
fn repeated_evaluation_does_not_allocate() {
    let synapse = synapse();
    let mut state = synapse.state();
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
    // WHY: the first evaluation copies the caption into the state's text buffer; after that the
    // buffer is reused.
    synapse.evaluate(&inputs, clock, &mut state);

    let allocations = allocation_counter::measure(|| {
        for _ in 0..1_000 {
            synapse.evaluate(&inputs, clock, &mut state);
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
}
