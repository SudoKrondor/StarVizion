//! Evaluating a compiled expression again and again allocates nothing, whether it succeeds or
//! fails, and whether or not it remembers through `smooth()` and `rising()`
//! (`docs/CODING_STANDARD.md`, Concurrency and the Render Loop).

use starvizion_starcalc::{
    Color, CompiledExpr, Context, EvalError, Expect, Frame, Value, ValueType, compile,
};

const INPUTS: [Value<'static>; 4] = [
    Value::Number(0.25),
    Value::Number(0.0),
    Value::Boolean(true),
    Value::Text("Speed"),
];

fn compiled(source: &str, expect: Expect) -> CompiledExpr {
    let mut context = Context::neuronode();
    for (name, value_type) in [
        ("throttle", ValueType::Number),
        ("zero", ValueType::Number),
        ("fire", ValueType::Boolean),
        ("label", ValueType::Text),
    ] {
        context.add_input(name, value_type).unwrap();
    }
    context.add_local("angle", ValueType::Number).unwrap();
    compile(source, &context, expect).unwrap()
}

#[test]
fn repeated_evaluation_does_not_allocate() {
    let expressions = [
        compiled(
            "clamp(max(throttle, -1, angle) * centerX + sin(time), 0, width)",
            Expect::Type(ValueType::Number),
        ),
        compiled(
            "fire && label == \"Speed\" ? lerp(#00FF00, #FF0000, throttle) : rgba(1, 0, 0, 1)",
            Expect::Type(ValueType::Color),
        ),
        compiled("fire ? label : \"off\"", Expect::Type(ValueType::Text)),
        compiled("cos(t) * centerX", Expect::SweepPoint),
        compiled("throttle / zero", Expect::Any),
        compiled(
            "smooth(throttle, 5) + (rising(fire) ? smooth(angle, 2) : 0)",
            Expect::Type(ValueType::Number),
        ),
    ];
    let mut memories: Vec<_> = expressions.iter().map(CompiledExpr::memory).collect();
    let locals = [Value::Number(90.0)];
    let frame = Frame {
        inputs: &INPUTS,
        locals: &locals,
        width: 800.0,
        height: 600.0,
        time: 1.5,
        delta_time: 1.0 / 144.0,
        sweep_parameter: Some(0.5),
    };
    let mut results = Vec::with_capacity(expressions.len());

    let allocations = allocation_counter::measure(|| {
        for _ in 0..1_000 {
            results.clear();
            let evaluations = expressions.iter().zip(&mut memories);
            results.extend(evaluations.map(|(expr, memory)| expr.evaluate(&frame, memory)));
        }
    });

    assert_eq!(allocations.count_total, 0);
    let quarter_from_green_to_red = Color {
        r: 64,
        g: 191,
        b: 0,
        a: 255,
    };
    assert_eq!(results[1], Ok(Value::Color(quarter_from_green_to_red)));
    assert_eq!(results[2], Ok(Value::Text("Speed")));
    assert_eq!(results[4], Err(EvalError::DivisionByZero));
}
