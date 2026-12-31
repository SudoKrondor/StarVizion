//! Turns source text into a compiled expression: parses it, resolves every name against its
//! [`Context`] and checks the type and name rules in the design doc's Language Rules.

use crate::color::Color;
use crate::context::{self, Context, PRESSED, ValueType, Variable};
use crate::copies::CopyWord;
use crate::error::{CompileError, CompileErrorKind, Span};
use crate::evaluate::{self, Frame, Halt, Memory, Value};
use crate::functions::{self, Function, Signature};
use crate::lexer::FieldOwner;
use crate::parser::{self, BinaryOp, Expr, ExprKind, UnaryOp};

/// What an expression is written for, which decides the type it must produce and whether
/// `engram.<name>` is available.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    /// A local: any type, which [`CompiledExpr::result_type`] reports.
    Any,
    /// A Synapse output or a number of an Engram, of this type.
    Type(ValueType),
    /// A Synapse slot of this type, run once for each Engram on the Object pins, which may read
    /// that Engram's fields as `engram.<name>` (D33). Only with a Synapse's [`Context`].
    Slot(ValueType),
}

/// An expression that has been checked and is ready to evaluate. Its names are resolved to the
/// inputs, locals and variables of the context it was compiled against.
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledExpr {
    root: Node,
    result_type: ValueType,
    /// How many `smooth()` calls the expression makes, each with its own memory slot.
    smooth_calls: usize,
    /// How many `rising()` calls the expression makes, each with its own memory slot.
    rising_calls: usize,
    /// How many `spin()` calls the expression makes, each with its own memory slot.
    spin_calls: usize,
}

impl CompiledExpr {
    /// The type the expression produces.
    pub fn result_type(&self) -> ValueType {
        self.result_type
    }

    /// A fresh [`Memory`] for this expression's `smooth()`, `rising()` and `spin()` calls, as on their first
    /// frame. Make it once and hand it to every [`CompiledExpr::evaluate`]; this allocates, so it
    /// does not belong on the per-frame path.
    pub(crate) fn memory(&self) -> Memory {
        Memory::new(self.smooth_calls, self.rising_calls, self.spin_calls)
    }

    /// Whether it reads the input at `index` in its context, in any branch.
    pub(crate) fn reads_input(&self, index: usize) -> bool {
        self.root.reads(Variable::Input(index))
    }

    /// Whether it reads the Synapse's own size or place, itself or through one of the locals of `context`.
    pub(crate) fn is_after_area(&self, context: &Context) -> bool {
        let reads =
            |node: &Node| matches!(node, Node::Variable(read) if context.is_after_area(*read));
        self.root.any(&reads)
    }

    /// Evaluates the expression against `frame`. The value has [`CompiledExpr::result_type`]'s
    /// type. Its `smooth()`, `rising()` and `spin()` calls read and update `memory`; a call in a branch that
    /// is not taken leaves its slot as it was. Text it builds with `+` or `format()` is written
    /// into `memory`'s buffers, which the value borrows, so this allocates only when a text grows
    /// longer than any before it.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Failed`] with an [`EvalError`](crate::EvalError) for a runtime failure: division or `%` by
    /// zero, an infinite or NaN result, `clamp` with its minimum above its maximum, a failed local
    /// it reads, an Engram setting the Engram does not have, or `format()` with decimals that are
    /// not a whole number from 0 to 10.
    /// Returns [`Halt::KeepEngramValue`] when a line of a copy reads one
    /// that left the Engram its own value.
    ///
    /// # Panics
    ///
    /// If `frame` does not match the context the expression was compiled against (a missing or
    /// wrongly typed input or local, or no `t` for a line of a custom shape), or if `memory` was not
    /// made by this expression's [`CompiledExpr::memory`].
    pub(crate) fn evaluate<'a>(
        &'a self,
        frame: &Frame<'a>,
        memory: &'a mut Memory,
    ) -> Result<Value<'a>, Halt> {
        assert!(
            memory.fits(self.smooth_calls, self.rising_calls, self.spin_calls),
            "the memory was made by this expression's `memory()`"
        );
        evaluate::evaluate(&self.root, self.result_type, frame, memory)
    }

    /// Whether the expression is evaluated every frame, not only when an input changes (D22): it
    /// reads `time` or `deltaTime`, or calls `smooth()` or `spin()` (which move on every frame) or
    /// `rising()` (which must turn false again the frame after it fires). A branch that is not taken still
    /// counts.
    pub fn ticks(&self) -> bool {
        self.root.ticks()
    }
}

/// Compiles one expression against `context`.
///
/// # Errors
///
/// Returns a [`CompileError`] whose span marks the offending text when `source` does not parse,
/// names something the context does not have, breaks a type rule, calls a function wrongly or does
/// not produce the type `expect` asks for.
///
/// # Panics
///
/// If `expect` is [`Expect::Slot`] and `context` is not a Synapse's: only Synapses have slots.
pub fn compile(
    source: &str,
    context: &Context,
    expect: Expect,
) -> Result<CompiledExpr, CompileError> {
    compile_with_options(source, context, expect, None)
}

/// A setting picked from a list, as the slot driving it sees it: its name, and the options it
/// may name bare.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ListSlot<'a> {
    pub field: &'a str,
    pub options: &'a [String],
}

/// [`compile`], for the slot of a setting picked from a list when `list` is given: a name that is
/// no input or Variable may be one of its options, and is then that option's text (D66).
pub(crate) fn compile_with_options(
    source: &str,
    context: &Context,
    expect: Expect,
    list: Option<ListSlot<'_>>,
) -> Result<CompiledExpr, CompileError> {
    let in_slot = matches!(expect, Expect::Slot(_)) || context.is_copies();
    assert!(!in_slot || context.is_synapse(), "only a Synapse has slots");
    let expr = parser::parse(source)?;
    let span = expr.span;
    let mut checker = Checker {
        context,
        in_slot,
        list,
        smooth_calls: 0,
        rising_calls: 0,
        spin_calls: 0,
    };
    let (root, result_type) = checker.check(expr)?;
    let expected = match expect {
        Expect::Any => result_type,
        Expect::Type(expected) | Expect::Slot(expected) => expected,
    };
    if result_type != expected {
        let kind = CompileErrorKind::ResultType {
            expected,
            found: result_type,
        };
        return Err(CompileError::new(kind, span));
    }
    Ok(CompiledExpr {
        root,
        result_type,
        smooth_calls: checker.smooth_calls,
        rising_calls: checker.rising_calls,
        spin_calls: checker.spin_calls,
    })
}

/// A compiled expression's tree. Operators and functions are resolved to what their operand types
/// need, so evaluation never checks a type.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    Number(f64),
    Boolean(bool),
    Color(Color),
    Text(String),
    Variable(Variable),
    Unary {
        op: UnaryOp,
        operand: Box<Node>,
    },
    Binary {
        op: BinaryOp,
        /// The type of both operands, which tells `+` and `==` what they work on.
        operand_type: ValueType,
        left: Box<Node>,
        right: Box<Node>,
    },
    Conditional {
        condition: Box<Node>,
        if_true: Box<Node>,
        if_false: Box<Node>,
    },
    Call {
        function: Function,
        args: Vec<Node>,
    },
    /// `smooth(value, speed)`, remembering its last output in its memory slot.
    Smooth {
        slot: usize,
        value: Box<Node>,
        speed: Box<Node>,
    },
    /// `rising(onoff)`, remembering its last value in its memory slot.
    Rising {
        slot: usize,
        value: Box<Node>,
    },
    /// `spin(value, speed)`, remembering the angle it reached in its memory slot.
    Spin {
        slot: usize,
        value: Box<Node>,
        speed: Box<Node>,
    },
    /// `pick(which, first, second, ...)`.
    Pick {
        which: Box<Node>,
        values: Vec<Node>,
    },
}

impl Node {
    fn ticks(&self) -> bool {
        self.any(&|node| {
            matches!(
                node,
                Node::Variable(Variable::Time | Variable::DeltaTime)
                    | Node::Smooth { .. }
                    | Node::Rising { .. }
                    | Node::Spin { .. }
            )
        })
    }

    fn reads(&self, variable: Variable) -> bool {
        self.any(&|node| matches!(node, Node::Variable(read) if *read == variable))
    }

    /// Whether `is_it` holds for this node or one under it.
    fn any(&self, is_it: &impl Fn(&Node) -> bool) -> bool {
        is_it(self)
            || match self {
                Node::Variable(_)
                | Node::Number(_)
                | Node::Boolean(_)
                | Node::Color(_)
                | Node::Text(_) => false,
                Node::Unary { operand, .. } => operand.any(is_it),
                Node::Binary { left, right, .. } => left.any(is_it) || right.any(is_it),
                Node::Conditional {
                    condition,
                    if_true,
                    if_false,
                } => condition.any(is_it) || if_true.any(is_it) || if_false.any(is_it),
                Node::Call { args, .. } => args.iter().any(|arg| arg.any(is_it)),
                Node::Smooth { value, speed, .. } | Node::Spin { value, speed, .. } => {
                    value.any(is_it) || speed.any(is_it)
                }
                Node::Rising { value, .. } => value.any(is_it),
                Node::Pick { which, values } => {
                    which.any(is_it) || values.iter().any(|value| value.any(is_it))
                }
            }
    }
}

type Checked = Result<(Node, ValueType), CompileError>;

struct Checker<'a> {
    context: &'a Context,
    /// Compiling a Synapse slot, which may read `engram.<name>` and `kinesis.<name>`.
    in_slot: bool,
    /// Compiling the slot of a setting picked from a list, whose options are names here.
    list: Option<ListSlot<'a>>,
    /// The `smooth()` calls checked so far, which number their memory slots.
    smooth_calls: usize,
    /// The `rising()` calls checked so far, which number their memory slots.
    rising_calls: usize,
    /// The `spin()` calls checked so far, which number their memory slots.
    spin_calls: usize,
}

impl Checker<'_> {
    fn check(&mut self, expr: Expr) -> Checked {
        let span = expr.span;
        match expr.kind {
            ExprKind::Number(value) => Ok((Node::Number(value), ValueType::Number)),
            ExprKind::Bool(value) => Ok((Node::Boolean(value), ValueType::Boolean)),
            ExprKind::Color(color) => Ok((Node::Color(color), ValueType::Color)),
            ExprKind::Text(text) => Ok((Node::Text(text), ValueType::Text)),
            ExprKind::Name(name) => self.name(name, span),
            ExprKind::Field(owner, field) => self.field(owner, field, span),
            ExprKind::Unary { op, operand } => self.unary(op, *operand, span),
            ExprKind::Binary { op, left, right } => self.binary(op, *left, *right, span),
            ExprKind::Conditional {
                condition,
                if_true,
                if_false,
            } => self.conditional(*condition, *if_true, *if_false, span),
            ExprKind::Call {
                name,
                name_span,
                args,
            } => self.call(name, name_span, args),
        }
    }

    fn name(&self, name: String, span: Span) -> Checked {
        let number = |variable| Ok((Node::Variable(variable), ValueType::Number));
        if self.context.is_synapse()
            && let Some(variable) = context::size_variable(&name)
        {
            self.check_no_circle(variable, &name, span)?;
            return number(variable);
        }
        if self.context.is_shape() && name == "t" {
            return number(Variable::SweepParameter);
        }
        if self.context.is_engram() && !matches!(name.as_str(), "pi" | "e") {
            if let Some((variable, value_type)) = self.context.find(&name) {
                return Ok((Node::Variable(variable), value_type));
            }
            let kind = if functions::is_function_name(&name) {
                CompileErrorKind::FunctionWithoutCall(name)
            } else if self.context.is_shape() && !context::is_reserved(&name) {
                CompileErrorKind::UnknownInShape(name)
            } else {
                CompileErrorKind::NotInEngram(name)
            };
            return Err(CompileError::new(kind, span));
        }
        if let Some(owner) = FieldOwner::named(&name) {
            return Err(CompileError::new(
                CompileErrorKind::WithoutField(owner),
                span,
            ));
        }
        if let Some(word) = CopyWord::named(&name) {
            if self.context.is_copies() {
                return number(Variable::Copy(word));
            }
            let kind = CompileErrorKind::OnlyInCopies(name);
            return Err(CompileError::new(kind, span));
        }
        // WHY: a line such as `Width = 40` comes before a Signal called Width, as it is nearer.
        if let Some((variable, value_type)) = self.context.find_copy_line(&name) {
            return Ok((Node::Variable(variable), value_type));
        }
        if name == PRESSED && !self.context.is_copies() {
            if self.in_slot {
                return Ok((Node::Variable(Variable::Pressed), ValueType::Boolean));
            }
            return Err(CompileError::new(CompileErrorKind::PressedOutsideRow, span));
        }
        match name.as_str() {
            "pi" => return Ok((Node::Number(std::f64::consts::PI), ValueType::Number)),
            "e" => return Ok((Node::Number(std::f64::consts::E), ValueType::Number)),
            "time" => return number(Variable::Time),
            "deltaTime" => return number(Variable::DeltaTime),
            _ => {}
        }
        if context::is_never_in_synapse(&name) {
            return Err(CompileError::new(
                CompileErrorKind::NotInSynapse(name),
                span,
            ));
        }
        if let Some((variable, value_type)) = self.context.find(&name) {
            self.check_no_circle(variable, &name, span)?;
            return Ok((Node::Variable(variable), value_type));
        }
        // WHY: an input or a Variable called `Solid` comes first (Refactor 7b).
        if let Some(list) = self.list
            && list.options.contains(&name)
        {
            return Ok((Node::Text(name), ValueType::Text));
        }
        let kind = match self.list {
            _ if functions::is_function_name(&name) => CompileErrorKind::FunctionWithoutCall(name),
            Some(list) => CompileErrorKind::UnknownOption {
                found: name,
                field: list.field.to_owned(),
                options: list.options.to_vec(),
            },
            None if self.context.is_copies() => CompileErrorKind::UnknownInCopies(name),
            None => CompileErrorKind::UnknownName(name),
        };
        Err(CompileError::new(kind, span))
    }

    /// Refuses `variable`, called `name`, in a formula of the Synapse's own size and place that it is worked out
    /// from.
    fn check_no_circle(
        &self,
        variable: Variable,
        name: &str,
        span: Span,
    ) -> Result<(), CompileError> {
        if self.context.is_area() && self.context.is_after_area(variable) {
            let kind = CompileErrorKind::AreaReadsItself(name.to_owned());
            return Err(CompileError::new(kind, span));
        }
        Ok(())
    }

    /// `engram.<name>`, `kinesis.<name>` or `glia.<name>`: a value the slot's Engram, the Kinesis or
    /// the Glia came in with.
    fn field(&self, owner: FieldOwner, field: String, span: Span) -> Checked {
        if !self.in_slot {
            return Err(CompileError::new(
                CompileErrorKind::OutsideSlot(owner),
                span,
            ));
        }
        let Some((index, value_type)) = self.context.find_field(owner, &field) else {
            return Err(CompileError::new(self.unknown_field(owner, field), span));
        };
        Ok((Node::Variable(Variable::Field(index)), value_type))
    }

    /// What is wrong with a field `owner` does not have, and what may have been meant.
    fn unknown_field(&self, owner: FieldOwner, found: String) -> CompileErrorKind {
        let names = || self.context.field_names(owner);
        if let Some(meant) = names().find(|name| name.eq_ignore_ascii_case(&found)) {
            let field = meant.to_owned();
            return CompileErrorKind::FieldCase {
                owner,
                found,
                field,
            };
        }
        match owner {
            FieldOwner::Engram => CompileErrorKind::UnknownEngramField(found),
            FieldOwner::Kinesis if names().next().is_none() => CompileErrorKind::NoKinesis(found),
            FieldOwner::Kinesis => {
                // WHY: `kinesis.X` is what one types first, and three of its fields end in X.
                let part = found.to_ascii_lowercase();
                let meant = names().filter(|name| name.to_ascii_lowercase().contains(&part));
                let meant = meant.take(2).map(str::to_owned).collect();
                CompileErrorKind::UnknownKinesisField { found, meant }
            }
            FieldOwner::Glia if names().next().is_none() => CompileErrorKind::NoGlia(found),
            FieldOwner::Glia => CompileErrorKind::UnknownGliaField(found),
        }
    }

    fn unary(&mut self, op: UnaryOp, operand: Expr, span: Span) -> Checked {
        let (operand, found) = self.check(operand)?;
        let (operator, expected) = match op {
            UnaryOp::Negate => ("-", ValueType::Number),
            UnaryOp::Not => ("!", ValueType::Boolean),
        };
        if found != expected {
            let kind = CompileErrorKind::OperandType {
                operator,
                expected: expected.with_article(),
                found,
            };
            return Err(CompileError::new(kind, span));
        }
        let node = Node::Unary {
            op,
            operand: Box::new(operand),
        };
        Ok((node, expected))
    }

    fn binary(&mut self, op: BinaryOp, left: Expr, right: Expr, span: Span) -> Checked {
        let (left, left_type) = self.check(left)?;
        let (right, right_type) = self.check(right)?;
        let Some(result_type) = binary_result(op, left_type, right_type) else {
            let kind = CompileErrorKind::OperandTypes {
                operator: symbol(op),
                expected: operand_rule(op),
                left: left_type,
                right: right_type,
            };
            return Err(CompileError::new(kind, span));
        };
        let node = Node::Binary {
            op,
            operand_type: left_type,
            left: Box::new(left),
            right: Box::new(right),
        };
        Ok((node, result_type))
    }

    fn conditional(
        &mut self,
        condition: Expr,
        if_true: Expr,
        if_false: Expr,
        span: Span,
    ) -> Checked {
        let condition_span = condition.span;
        let (condition, condition_type) = self.check(condition)?;
        if condition_type != ValueType::Boolean {
            let kind = CompileErrorKind::ConditionNotBoolean(condition_type);
            return Err(CompileError::new(kind, condition_span));
        }
        let (if_true, true_type) = self.check(if_true)?;
        let (if_false, false_type) = self.check(if_false)?;
        if true_type != false_type {
            let kind = CompileErrorKind::BranchesDiffer {
                if_true: true_type,
                if_false: false_type,
            };
            return Err(CompileError::new(kind, span));
        }
        let node = Node::Conditional {
            condition: Box::new(condition),
            if_true: Box::new(if_true),
            if_false: Box::new(if_false),
        };
        Ok((node, true_type))
    }

    fn call(&mut self, name: String, name_span: Span, args: Vec<Expr>) -> Checked {
        let Some(builtin) = functions::find(&name) else {
            let kind = CompileErrorKind::UnknownFunction(name);
            return Err(CompileError::new(kind, name_span));
        };
        if !builtin.accepts(args.len()) {
            let kind = CompileErrorKind::WrongArgumentCount {
                function: builtin.name,
                expected: builtin.arity,
                found: args.len(),
            };
            return Err(CompileError::new(kind, name_span));
        }
        let (function, result_type) = match builtin.signature {
            Signature::Lerp => return self.lerp(args),
            Signature::Dark => return self.dark(args),
            Signature::Pick => return self.pick(args),
            Signature::Smooth | Signature::Rising | Signature::Spin if self.context.is_engram() => {
                let kind = CompileErrorKind::NotInEngram(format!("{}()", builtin.name));
                return Err(CompileError::new(kind, name_span));
            }
            Signature::Smooth => return self.smooth(args),
            Signature::Rising => return self.rising(args),
            Signature::Spin => return self.spin(args),
            Signature::Numbers { function, result } => (function, result),
        };
        let args = args
            .into_iter()
            .map(|arg| self.argument(builtin.name, arg, ValueType::Number))
            .collect::<Result<_, _>>()?;
        Ok((Node::Call { function, args }, result_type))
    }

    /// `lerp(a, b, factor)` blends two numbers or two colors.
    fn lerp(&mut self, args: Vec<Expr>) -> Checked {
        let [a, b, factor] =
            <[Expr; 3]>::try_from(args).expect("the caller checked that lerp has 3 arguments");
        let a_span = a.span;
        let (a, a_type) = self.check(a)?;
        let function = match a_type {
            ValueType::Number => Function::LerpNumber,
            ValueType::Color => Function::LerpColor,
            found => {
                let kind = CompileErrorKind::ArgumentType {
                    function: "lerp",
                    expected: "a number or a color",
                    found,
                };
                return Err(CompileError::new(kind, a_span));
            }
        };
        let b = self.argument("lerp", b, a_type)?;
        let factor = self.argument("lerp", factor, ValueType::Number)?;
        let node = Node::Call {
            function,
            args: vec![a, b, factor],
        };
        Ok((node, a_type))
    }

    /// `dark(colour, amount)` darkens a color.
    fn dark(&mut self, args: Vec<Expr>) -> Checked {
        let [colour, amount] =
            <[Expr; 2]>::try_from(args).expect("the caller checked that dark has 2 arguments");
        let colour = self.argument("dark", colour, ValueType::Color)?;
        let amount = self.argument("dark", amount, ValueType::Number)?;
        let node = Node::Call {
            function: Function::Dark,
            args: vec![colour, amount],
        };
        Ok((node, ValueType::Color))
    }

    /// `pick(which, first, second, ...)` gives one of the values, which are all of one type.
    fn pick(&mut self, args: Vec<Expr>) -> Checked {
        let mut args = args.into_iter();
        let mut next = || {
            args.next()
                .expect("the caller checked that pick has 2 or more")
        };
        let (which, first) = (next(), next());
        let which = Box::new(self.argument("pick", which, ValueType::Number)?);
        let (first, value_type) = self.check(first)?;
        let mut values = vec![first];
        for value in args {
            values.push(self.argument("pick", value, value_type)?);
        }
        Ok((Node::Pick { which, values }, value_type))
    }

    /// `smooth(value, speed)` takes the next `smooth()` memory slot.
    fn smooth(&mut self, args: Vec<Expr>) -> Checked {
        let [value, speed] =
            <[Expr; 2]>::try_from(args).expect("the caller checked that smooth has 2 arguments");
        let value = self.argument("smooth", value, ValueType::Number)?;
        let speed = self.argument("smooth", speed, ValueType::Number)?;
        let node = Node::Smooth {
            slot: self.smooth_calls,
            value: Box::new(value),
            speed: Box::new(speed),
        };
        self.smooth_calls += 1;
        Ok((node, ValueType::Number))
    }

    /// `rising(onoff)` takes the next `rising()` memory slot.
    fn rising(&mut self, args: Vec<Expr>) -> Checked {
        let [value] =
            <[Expr; 1]>::try_from(args).expect("the caller checked that rising has 1 argument");
        let value = self.argument("rising", value, ValueType::Boolean)?;
        let node = Node::Rising {
            slot: self.rising_calls,
            value: Box::new(value),
        };
        self.rising_calls += 1;
        Ok((node, ValueType::Boolean))
    }

    /// `spin(value, speed)` takes the next `spin()` memory slot.
    fn spin(&mut self, args: Vec<Expr>) -> Checked {
        let [value, speed] =
            <[Expr; 2]>::try_from(args).expect("the caller checked that spin has 2 arguments");
        let value = self.argument("spin", value, ValueType::Number)?;
        let speed = self.argument("spin", speed, ValueType::Number)?;
        let node = Node::Spin {
            slot: self.spin_calls,
            value: Box::new(value),
            speed: Box::new(speed),
        };
        self.spin_calls += 1;
        Ok((node, ValueType::Number))
    }

    fn argument(
        &mut self,
        function: &'static str,
        arg: Expr,
        expected: ValueType,
    ) -> Result<Node, CompileError> {
        let span = arg.span;
        let (node, found) = self.check(arg)?;
        if found != expected {
            let kind = CompileErrorKind::ArgumentType {
                function,
                expected: expected.with_article(),
                found,
            };
            return Err(CompileError::new(kind, span));
        }
        Ok(node)
    }
}

/// The type a binary operator produces from these operand types, or `None` if it does not take them.
fn binary_result(op: BinaryOp, left: ValueType, right: ValueType) -> Option<ValueType> {
    use BinaryOp::*;
    use ValueType::{Boolean, Number, Text};
    match (op, left, right) {
        (Add, Number, Number) | (Add, Text, Text) => Some(left),
        (Power | Multiply | Divide | Remainder | Subtract, Number, Number) => Some(Number),
        (Less | LessOrEqual | Greater | GreaterOrEqual, Number, Number) => Some(Boolean),
        (Equal | NotEqual, _, _) if left == right => Some(Boolean),
        (And | Or, Boolean, Boolean) => Some(Boolean),
        _ => None,
    }
}

/// What a binary operator takes, as an error message says it.
fn operand_rule(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "two numbers or two texts",
        BinaryOp::Equal | BinaryOp::NotEqual => "two values of the same type",
        BinaryOp::And | BinaryOp::Or => "two booleans",
        _ => "two numbers",
    }
}

fn symbol(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Power => "^",
        BinaryOp::Multiply => "*",
        BinaryOp::Divide => "/",
        BinaryOp::Remainder => "%",
        BinaryOp::Add => "+",
        BinaryOp::Subtract => "-",
        BinaryOp::Less => "<",
        BinaryOp::LessOrEqual => "<=",
        BinaryOp::Greater => ">",
        BinaryOp::GreaterOrEqual => ">=",
        BinaryOp::Equal => "==",
        BinaryOp::NotEqual => "!=",
        BinaryOp::And => "&&",
        BinaryOp::Or => "||",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ParseErrorKind;
    use crate::functions::Arity;
    use CompileErrorKind as K;
    use ValueType::{Boolean, Color, Number, Text};

    /// A Synapse with one input of each type.
    fn synapse() -> Context {
        let mut context = Context::synapse();
        context.add_input("wheel", Number).unwrap();
        context.add_input("fire", Boolean).unwrap();
        context.add_input("tint", Color).unwrap();
        context.add_input("label", Text).unwrap();
        context
    }

    fn type_of(source: &str) -> ValueType {
        compile(source, &synapse(), Expect::Any)
            .unwrap_or_else(|error| panic!("{source:?}: {error}"))
            .result_type()
    }

    fn error_in(source: &str, context: &Context, expect: Expect) -> (CompileErrorKind, Span) {
        let error = compile(source, context, expect).unwrap_err();
        (error.kind().clone(), error.span())
    }

    fn error(source: &str) -> (CompileErrorKind, Span) {
        error_in(source, &synapse(), Expect::Any)
    }

    fn span(start: usize, end: usize) -> Span {
        Span::new(start, end)
    }

    #[test]
    fn literals_constants_and_variables_have_their_types() {
        for (source, expected) in [
            ("1.5", Number),
            ("true", Boolean),
            ("#FF8800", Color),
            ("\"Speed: \"", Text),
            ("pi", Number),
            ("e", Number),
            ("time", Number),
            ("deltaTime", Number),
            ("VizletWidth", Number),
            ("VizletHeight", Number),
            ("SynapseWidth", Number),
            ("SynapseY", Number),
            ("wheel", Number),
            ("fire", Boolean),
            ("tint", Color),
            ("label", Text),
        ] {
            assert_eq!(type_of(source), expected, "{source}");
        }
    }

    #[test]
    fn constants_fold_to_their_values() {
        let compiled = compile("pi", &synapse(), Expect::Any).unwrap();
        assert_eq!(compiled.root, Node::Number(std::f64::consts::PI));
    }

    #[test]
    fn a_local_sees_only_the_locals_above_it() {
        let mut context = synapse();
        let first = compile("wheel * 450", &context, Expect::Any).unwrap();
        context.add_local("angle", first.result_type()).unwrap();
        assert_eq!(
            compile("angle > 90", &context, Expect::Any)
                .unwrap()
                .result_type(),
            Boolean
        );
        assert_eq!(
            error_in("later + 1", &context, Expect::Any),
            (K::UnknownName("later".to_owned()), span(0, 5))
        );
    }

    #[test]
    fn unknown_names_and_functions() {
        assert_eq!(
            error("wheels + 1"),
            (K::UnknownName("wheels".to_owned()), span(0, 6))
        );
        assert_eq!(
            error("Wheel"),
            (K::UnknownName("Wheel".to_owned()), span(0, 5))
        );
        assert_eq!(
            error("1 + sine(2)"),
            (K::UnknownFunction("sine".to_owned()), span(4, 8))
        );
        assert_eq!(
            error("wheel(2)"),
            (K::UnknownFunction("wheel".to_owned()), span(0, 5))
        );
        assert_eq!(
            error("sin + 1"),
            (K::FunctionWithoutCall("sin".to_owned()), span(0, 3))
        );
    }

    #[test]
    fn operators_produce_their_types() {
        for (source, expected) in [
            ("-wheel ^ 2 * 3 / 4 % 5 - 6", Number),
            ("label + \"!\"", Text),
            ("wheel < 1 && wheel >= -1", Boolean),
            ("!fire || false", Boolean),
            ("tint == #FF0000", Boolean),
            ("label != \"\"", Boolean),
            ("fire == true", Boolean),
        ] {
            assert_eq!(type_of(source), expected, "{source}");
        }
    }

    #[test]
    fn operators_refuse_other_types() {
        let operands = |operator, expected, left, right| K::OperandTypes {
            operator,
            expected,
            left,
            right,
        };
        let any_same = "two values of the same type";
        let numbers_or_texts = "two numbers or two texts";
        for (source, expected) in [
            ("true + 1", operands("+", numbers_or_texts, Boolean, Number)),
            ("\"5\" == 5", operands("==", any_same, Text, Number)),
            ("label + 1", operands("+", numbers_or_texts, Text, Number)),
            ("tint + tint", operands("+", numbers_or_texts, Color, Color)),
            ("1 < 2 < 3", operands("<", "two numbers", Boolean, Number)),
            ("tint < tint", operands("<", "two numbers", Color, Color)),
            ("fire && 1", operands("&&", "two booleans", Boolean, Number)),
            ("1 % fire", operands("%", "two numbers", Number, Boolean)),
            ("label * 2", operands("*", "two numbers", Text, Number)),
        ] {
            assert_eq!(error(source), (expected, span(0, source.len())), "{source}");
        }
        assert_eq!(
            error("-fire"),
            (
                K::OperandType {
                    operator: "-",
                    expected: "a number",
                    found: Boolean
                },
                span(0, 5)
            )
        );
        assert_eq!(
            error("!wheel"),
            (
                K::OperandType {
                    operator: "!",
                    expected: "a boolean",
                    found: Number
                },
                span(0, 6)
            )
        );
    }

    #[test]
    fn conditionals_need_a_boolean_and_matching_branches() {
        assert_eq!(type_of("fire ? #FF0000 : #00FF00"), Color);
        assert_eq!(
            error("wheel ? 1 : 2"),
            (K::ConditionNotBoolean(Number), span(0, 5))
        );
        assert_eq!(
            error("fire ? 1 : \"one\""),
            (
                K::BranchesDiffer {
                    if_true: Number,
                    if_false: Text
                },
                span(0, 16)
            )
        );
    }

    #[test]
    fn every_function_takes_its_number_of_arguments() {
        let functions = [
            ("sin", Arity::Exactly(1)),
            ("cos", Arity::Exactly(1)),
            ("tan", Arity::Exactly(1)),
            ("abs", Arity::Exactly(1)),
            ("round", Arity::Exactly(1)),
            ("floor", Arity::Exactly(1)),
            ("ceiling", Arity::Exactly(1)),
            ("sqrt", Arity::Exactly(1)),
            ("ln", Arity::Exactly(1)),
            ("log10", Arity::Exactly(1)),
            ("exp", Arity::Exactly(1)),
            ("sign", Arity::Exactly(1)),
            ("deg", Arity::Exactly(1)),
            ("rad", Arity::Exactly(1)),
            ("atan2", Arity::Exactly(2)),
            ("length", Arity::Exactly(2)),
            ("min", Arity::AtLeast(2)),
            ("max", Arity::AtLeast(2)),
            ("walkx", Arity::AlongPoints),
            ("walky", Arity::AlongPoints),
            ("clamp", Arity::Exactly(3)),
            ("map", Arity::Exactly(5)),
            ("lerp", Arity::Exactly(3)),
            ("smooth", Arity::Exactly(2)),
            ("rising", Arity::Exactly(1)),
            ("spin", Arity::Exactly(2)),
            ("spread", Arity::Exactly(3)),
            ("deadzone", Arity::Exactly(2)),
            ("format", Arity::Exactly(2)),
            ("rgba", Arity::Exactly(4)),
            ("dark", Arity::Exactly(2)),
            ("pick", Arity::AtLeast(2)),
        ];
        let call = |name: &str, count: usize| {
            let argument = |position| match (name, position) {
                ("rising", _) => "true",
                ("dark", 0) => "#FF8800",
                _ => "1",
            };
            let arguments: Vec<_> = (0..count).map(argument).collect();
            format!("{name}({})", arguments.join(", "))
        };
        for (name, arity) in functions {
            let (fewest, too_many) = match arity {
                Arity::Exactly(n) => (n, Some(n + 1)),
                Arity::AtLeast(n) => (n, None),
                Arity::AlongPoints => (5, Some(6)),
            };
            type_of(&call(name, fewest));
            let mut wrong = vec![fewest - 1];
            wrong.extend(too_many);
            for found in wrong {
                let expected = K::WrongArgumentCount {
                    function: functions::find(name).unwrap().name,
                    expected: arity,
                    found,
                };
                assert_eq!(error(&call(name, found)), (expected, span(0, name.len())));
            }
        }
        assert_eq!(type_of("max(1, 2, 3, 4)"), Number);
    }

    #[test]
    fn functions_return_their_types_and_take_numbers() {
        assert_eq!(type_of("sin(rad(30))"), Number);
        assert_eq!(type_of("format(wheel, 1)"), Text);
        assert_eq!(type_of("rgba(wheel, 0, 0, 1)"), Color);
        assert_eq!(type_of("\"Speed: \" + format(wheel, 1)"), Text);
        assert_eq!(type_of("smooth(wheel, 2)"), Number);
        assert_eq!(type_of("rising(fire)"), Boolean);
        assert_eq!(type_of("spin(deadzone(wheel, 0.05), 180)"), Number);
        assert_eq!(type_of("length(wheel, 1)"), Number);
        assert_eq!(type_of("dark(tint, wheel)"), Color);
        assert_eq!(
            error("dark(wheel, 0.5)"),
            (
                K::ArgumentType {
                    function: "dark",
                    expected: "a color",
                    found: Number
                },
                span(5, 10)
            )
        );
        assert_eq!(
            error("rising(wheel)"),
            (
                K::ArgumentType {
                    function: "rising",
                    expected: "a boolean",
                    found: Number
                },
                span(7, 12)
            )
        );
        assert_eq!(
            error("smooth(wheel, fire)"),
            (
                K::ArgumentType {
                    function: "smooth",
                    expected: "a number",
                    found: Boolean
                },
                span(14, 18)
            )
        );
        assert_eq!(
            error("clamp(wheel, fire, 1)"),
            (
                K::ArgumentType {
                    function: "clamp",
                    expected: "a number",
                    found: Boolean
                },
                span(13, 17)
            )
        );
    }

    #[test]
    fn lerp_blends_two_numbers_or_two_colors() {
        assert_eq!(type_of("lerp(0, 10, wheel)"), Number);
        assert_eq!(type_of("lerp(#00FF00, #FF0000, wheel)"), Color);
        let argument = |expected, found| K::ArgumentType {
            function: "lerp",
            expected,
            found,
        };
        assert_eq!(
            error("lerp(tint, 1, 0.5)"),
            (argument("a color", Number), span(11, 12))
        );
        assert_eq!(
            error("lerp(fire, fire, 0.5)"),
            (argument("a number or a color", Boolean), span(5, 9))
        );
        assert_eq!(
            error("lerp(tint, tint, tint)"),
            (argument("a number", Color), span(17, 21))
        );
    }

    #[test]
    fn t_is_only_for_the_lines_of_a_shape_and_nothing_there_remembers() {
        let mut engram = Context::engram();
        engram.add_input("Radius", Number).unwrap();
        let refused = |name: &str| K::NotInEngram(name.to_owned());
        assert_eq!(error_in("t", &engram, Expect::Any).0, refused("t"));
        let shape = engram.of_shape();
        assert!(compile("cos(t * 2 * pi) * Radius", &shape, Expect::Type(Number)).is_ok());
        for (source, name) in [
            ("smooth(t, 1)", "smooth()"),
            ("rising(t > 0)", "rising()"),
            ("spin(t, 180)", "spin()"),
            ("time", "time"),
        ] {
            assert_eq!(error_in(source, &shape, Expect::Any).0, refused(name));
        }
    }

    #[test]
    fn a_synapse_has_time_but_no_window_variables_or_t() {
        let mut context = Context::synapse();
        context.add_input("pitch", Number).unwrap();
        let output = compile(
            "sin(time) * pitch + deltaTime",
            &context,
            Expect::Type(Number),
        );
        assert!(output.is_ok());
        for name in ["width", "height", "centerX", "centerY", "aspectRatio", "t"] {
            assert_eq!(
                error_in(name, &context, Expect::Any),
                (K::NotInSynapse(name.to_owned()), span(0, name.len()))
            );
        }
    }

    /// A Synapse with the input `Axis1`, the local `Speed` and the Engram fields `Width` and
    /// `Colour`.
    fn synapse_with_engram_fields() -> Context {
        let mut context = Context::synapse();
        context.add_input("Axis1", Number).unwrap();
        context.add_local("Speed", Number).unwrap();
        context
            .add_field(FieldOwner::Engram, "Width", Number)
            .unwrap();
        context
            .add_field(FieldOwner::Engram, "Colour", Color)
            .unwrap();
        context
    }

    #[test]
    fn a_slot_reads_inputs_locals_and_its_engrams_fields() {
        let context = synapse_with_engram_fields();
        for (source, expect) in [
            ("Axis1 * Speed + engram.Width", Expect::Slot(Number)),
            ("dark(engram.Colour, 0.3)", Expect::Slot(Color)),
        ] {
            let compiled = compile(source, &context, expect);
            assert!(compiled.is_ok(), "{source}: {compiled:?}");
        }
        assert_eq!(
            error_in("engram.Colour", &context, Expect::Slot(Number)),
            (
                K::ResultType {
                    expected: Number,
                    found: Color
                },
                span(0, 13)
            )
        );
    }

    #[test]
    fn engram_is_read_only_in_a_slot_and_only_with_a_field() {
        let context = synapse_with_engram_fields();
        for expect in [Expect::Any, Expect::Type(Number)] {
            assert_eq!(
                error_in("1 + engram.Width", &context, expect),
                (K::OutsideSlot(FieldOwner::Engram), span(4, 16))
            );
        }
        assert_eq!(
            error_in("engram.Radius * 2", &context, Expect::Slot(Number)),
            (K::UnknownEngramField("Radius".to_owned()), span(0, 13))
        );
        assert_eq!(
            error_in("engram.width", &context, Expect::Slot(Number)),
            (
                K::FieldCase {
                    owner: FieldOwner::Engram,
                    found: "width".to_owned(),
                    field: "Width".to_owned()
                },
                span(0, 12)
            ),
            "names are case-sensitive, and the error names the field meant"
        );
        assert_eq!(
            error_in("engram.colour", &context, Expect::Slot(Color))
                .0
                .to_string(),
            "no Engram on this Synapse has `colour`; did you mean `engram.Colour`?"
        );
        assert_eq!(
            error_in("engram + 1", &context, Expect::Slot(Number)),
            (K::WithoutField(FieldOwner::Engram), span(0, 6))
        );
        assert_eq!(
            error_in("Axis1.x", &context, Expect::Slot(Number)),
            (K::Parse(ParseErrorKind::DotAfterName), span(0, 6))
        );
    }

    #[test]
    fn a_kinesis_is_read_like_an_engram_and_says_when_it_is_not_there() {
        let mut context = synapse_with_engram_fields();
        let slot = Expect::Slot(Number);
        let said = |source: &str, context: &Context| error_in(source, context, slot).0.to_string();
        assert_eq!(
            said("kinesis.PositionX", &context),
            "`kinesis.PositionX` needs a Kinesis on this Synapse"
        );
        for name in ["PositionX", "PositionY", "Rotation", "ScaleX", "ScaleY"] {
            context
                .add_field(FieldOwner::Kinesis, name, Number)
                .unwrap();
        }
        let source = "kinesis.PositionX + engram.Width";
        assert!(compile(source, &context, slot).is_ok());
        assert_eq!(
            said("kinesis.X", &context),
            "a Kinesis has no `X`; write `kinesis.PositionX` or `kinesis.ScaleX`"
        );
        assert_eq!(said("kinesis.Width", &context), "a Kinesis has no `Width`");
        assert_eq!(
            said("kinesis.positionX", &context),
            "a Kinesis has no `positionX`; did you mean `kinesis.PositionX`?"
        );
        assert_eq!(
            said("engram.PositionX", &context),
            "no Engram on this Synapse has `PositionX`"
        );
        assert_eq!(
            error_in("kinesis.Rotation", &context, Expect::Any).0,
            K::OutsideSlot(FieldOwner::Kinesis)
        );
    }

    #[test]
    fn a_glia_is_read_like_a_kinesis_and_says_when_it_is_not_there() {
        let mut context = synapse_with_engram_fields();
        let slot = Expect::Slot(Number);
        let said = |source: &str, context: &Context| error_in(source, context, slot).0.to_string();
        assert_eq!(
            said("glia.Opacity", &context),
            "`glia.Opacity` needs a Glia on this Synapse"
        );
        context
            .add_field(FieldOwner::Glia, "Opacity", Number)
            .unwrap();
        assert!(compile("glia.Opacity / 2", &context, slot).is_ok());
        assert_eq!(said("glia.Glow", &context), "a Glia has no `Glow`");
        assert_eq!(
            said("glia.opacity", &context),
            "a Glia has no `opacity`; did you mean `glia.Opacity`?"
        );
        assert_eq!(
            said("engram.Opacity", &context),
            "no Engram on this Synapse has `Opacity`"
        );
    }

    #[test]
    #[should_panic(expected = "only a Synapse has slots")]
    fn an_engram_has_no_slots() {
        // WHY: `compile` panics before it returns anything to look at.
        let _ = compile("1", &Context::engram(), Expect::Slot(Number));
    }

    #[test]
    fn an_output_or_property_must_produce_its_declared_type() {
        let mut context = Context::synapse();
        context.add_input("pitch", Number).unwrap();
        assert_eq!(
            error_in("pitch > 0", &context, Expect::Type(Number)),
            (
                K::ResultType {
                    expected: Number,
                    found: Boolean
                },
                span(0, 9)
            )
        );
        assert!(compile("pitch > 0", &context, Expect::Type(Boolean)).is_ok());
    }

    #[test]
    fn reports_whether_it_ticks() {
        for (source, expected) in [
            ("wheel * VizletWidth", false),
            ("sin(time)", true),
            ("wheel + deltaTime", true),
            ("fire ? 1 : -time", true),
            ("max(1, 2, abs(time))", true),
            ("smooth(wheel, 2)", true),
            ("fire ? 0 : smooth(wheel, 2)", true),
            ("rising(fire)", true),
            ("fire ? spin(wheel, 180) : 0", true),
            ("deadzone(wheel, 0.05)", false),
        ] {
            let compiled = compile(source, &synapse(), Expect::Any).unwrap();
            assert_eq!(compiled.ticks(), expected, "{source}");
        }
    }

    #[test]
    fn each_smooth_and_rising_call_has_its_own_slot() {
        let compiled = compile(
            "smooth(wheel, 1) + (rising(fire) ? smooth(smooth(wheel, 2), 3) : 0)",
            &synapse(),
            Expect::Any,
        )
        .unwrap();
        assert_eq!((compiled.smooth_calls, compiled.rising_calls), (3, 1));
        let Node::Binary { left, right, .. } = &compiled.root else {
            panic!("{:?}", compiled.root)
        };
        assert!(matches!(**left, Node::Smooth { slot: 0, .. }));
        let Node::Conditional {
            condition, if_true, ..
        } = &**right
        else {
            panic!("{right:?}")
        };
        assert!(matches!(**condition, Node::Rising { slot: 0, .. }));
        let Node::Smooth { slot: 2, value, .. } = &**if_true else {
            panic!("{if_true:?}")
        };
        assert!(matches!(**value, Node::Smooth { slot: 1, .. }));
    }

    #[test]
    fn parse_errors_keep_their_kind_and_span() {
        assert_eq!(
            error("1 +"),
            (
                K::Parse(ParseErrorKind::UnexpectedEnd {
                    expected: "a value"
                }),
                span(3, 3)
            )
        );
    }

    #[test]
    fn errors_display_as_editor_messages() {
        let message = |source| {
            compile(source, &synapse(), Expect::Any)
                .unwrap_err()
                .to_string()
        };
        assert_eq!(
            message("true + 1"),
            "`+` needs two numbers or two texts, found a boolean and a number"
        );
        assert_eq!(message("clamp(1, 2)"), "`clamp` takes 3 arguments, found 2");
        assert_eq!(message("sin()"), "`sin` takes 1 argument, found 0");
        assert_eq!(
            message("min(1)"),
            "`min` takes 2 or more arguments, found 1"
        );
        assert_eq!(
            message("walkx(0, 1, 2, 3)"),
            "`walkx` takes `t`, then an X and a Y for each of 2 or more points, found 4"
        );
    }
}
