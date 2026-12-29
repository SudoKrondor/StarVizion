//! Evaluating a Synapse again and again allocates nothing, whether its parts succeed or fail,
//! remember through `smooth()`, `rising()` and `spin()`, keep text, build text with `+` and `format()`, or
//! run slots for several Engrams and lines for a copy, one of them with settings missing
//! (`docs/CODING_STANDARD.md`, Concurrency and the Render Loop).

use starvizion_starcalc::{
    Clock, Color, CompiledSynapse, CopyCount, CopyOf, CopyTarget, EngramSettings, EngramValue,
    EvalError, FieldOwner, Outline, ShapeFormula, SynapseBuilder, Value, ValueType, VizletSize,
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
        (
            "reading",
            "caption + \": \" + format(throttle * 100, 1) + \"%\"",
        ),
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
        ("reading", ValueType::Text),
        ("reading + \"!\" == \"Speed: 25.0%!\"", ValueType::Boolean),
        ("format(throttle, 11)", ValueType::Text),
    ] {
        synapse.add_output(source, value_type).unwrap();
    }
    for (name, value_type) in [
        ("X", ValueType::Number),
        ("Width", ValueType::Number),
        ("Colour", ValueType::Color),
        ("Text", ValueType::Text),
    ] {
        synapse
            .add_field(FieldOwner::Engram, name, value_type)
            .unwrap();
    }
    for (field, source) in [
        ("X", "smooth(engram.X + throttle, 3)"),
        ("Width", "rising(fire) ? engram.Width : engram.Width / zero"),
        ("Colour", "fire ? dark(engram.Colour, 0.5) : #FF0000"),
        ("Text", "caption + \" \" + format(engram.X, 2)"),
    ] {
        synapse.add_slot(field, source).unwrap();
    }
    synapse.add_copies(CopyCount::new(3, 2).unwrap());
    for (target, source) in [
        (CopyTarget::Value("part"), "smooth(copy / copies, 5)"),
        (CopyTarget::Field("Width"), "engram.Width * part"),
        (CopyTarget::Field("Text"), "caption + format(column, 0)"),
        (
            CopyTarget::Number("OffsetX"),
            "spread(row, rows, VizletWidth)",
        ),
        (CopyTarget::Number("OffsetY"), "part / zero"),
        (
            CopyTarget::Value("turned"),
            "spin(deadzone(throttle, 0.05), 180)",
        ),
    ] {
        synapse.add_copy_line(target, source).unwrap();
    }
    synapse.build()
}

#[test]
fn repeated_evaluation_does_not_allocate() {
    let synapse = synapse();
    let copy = |index| Some(CopyOf { block: 0, index });
    let mut state = synapse.state_with_copies(&[copy(5), None]);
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
    let size = VizletSize {
        width: 300.0,
        height: 200.0,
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
        EngramValue::Missing,
        EngramValue::Missing,
    ];
    // WHY: the first evaluation writes the texts into the state's buffers; after that the buffers
    // are reused.
    synapse.evaluate(&inputs, &engrams, clock, size, &mut state);

    let allocations = allocation_counter::measure(|| {
        for _ in 0..1_000 {
            synapse.evaluate(&inputs, &engrams, clock, size, &mut state);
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
    assert_eq!(state.output(5), Value::Text("Speed: 25.0%"));
    assert_eq!(state.output(6), Value::Boolean(true));
    assert_eq!(state.output_failure(7), Some(EvalError::FormatDecimals));
    assert_eq!(state.slot(0, 3), Some(Value::Text("Speed 10.00")));
    assert_eq!(state.slot_failure(0, 1), Some(EvalError::DivisionByZero));
    assert_eq!(state.slot_failure(1, 1), None, "the Engram has no Width");
    assert_eq!(state.slot(1, 2), None, "it has no Colour");
    assert_eq!(state.slot(1, 3), None, "it has no Text");
    assert_eq!(state.copy_line(0, 2), Some(Value::Text("Speed3")));
    assert_eq!(state.copy_line(0, 3), Some(Value::Number(75.0)));
    assert_eq!(
        state.copy_line_failure(0, 4),
        Some(EvalError::DivisionByZero)
    );
}

#[test]
fn working_an_outline_out_again_does_not_allocate() {
    let settings = EngramSettings::new([("Size", ValueType::Number)]).unwrap();
    let source =
        "a = t * 2 * pi\nx = cos(a) * Size + walkx(t, 0, 0, 1, 0, 1, 1)\ny = sin(a) * Size";
    let formula = ShapeFormula::new(source, &settings).unwrap();
    let mut outline = Outline::default();
    let mut trace = |radius| {
        let values = [Value::Number(radius)];
        formula.trace(&values, (240, true), &mut outline).unwrap();
    };
    trace(1.0);
    let allocations = allocation_counter::measure(|| (0..100).for_each(|at| trace(f64::from(at))));
    assert_eq!(allocations.count_total, 0);
}
