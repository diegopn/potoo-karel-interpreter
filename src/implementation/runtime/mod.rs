use std::{collections::HashMap, fmt};

use super::{
    Color, Diagnostic, Direction, Expression, Host, Program, Span, Statement, Type, World,
    WorldEvent, parse,
};

#[derive(Clone, Debug)]
pub struct RuntimeError {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}:{}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}

impl std::error::Error for RuntimeError {}

#[derive(Debug)]
pub enum RunError {
    Parse(Vec<Diagnostic>),
    Runtime(RuntimeError),
    Host(String),
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(diagnostics) => {
                for (index, diagnostic) in diagnostics.iter().enumerate() {
                    if index != 0 {
                        formatter.write_str("\n")?;
                    }
                    write!(formatter, "{diagnostic}")?;
                }
                Ok(())
            }
            Self::Runtime(error) => write!(formatter, "{error}"),
            Self::Host(message) => write!(formatter, "world host failed: {message}"),
        }
    }
}

impl std::error::Error for RunError {}

pub fn run(source: &str, host: &mut impl Host) -> Result<(), RunError> {
    let program = parse(source).map_err(RunError::Parse)?;
    execute(&program, host)
}

pub fn execute(program: &Program, host: &mut impl Host) -> Result<(), RunError> {
    if program.validated.get().is_none() {
        validation::validate(program)?;
        let _ = program.validated.set(());
    }
    Machine::new(program).invoke("run", &[], Span::default(), host)?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Integer(i64),
    Real(f64),
    Boolean(bool),
    Color(Color),
    Unit,
}

impl Value {
    fn value_type(&self) -> Type {
        match self {
            Self::Integer(_) => Type::Integer,
            Self::Real(_) => Type::Real,
            Self::Boolean(_) => Type::Boolean,
            Self::Color(_) => Type::Color,
            Self::Unit => Type::Void,
        }
    }
}

#[derive(Clone)]
struct Local {
    ty: Type,
    value: Option<Value>,
}

struct Frame<'scope> {
    root: HashMap<&'scope str, Local>,
    first_nested: Option<HashMap<&'scope str, Local>>,
    nested: Vec<HashMap<&'scope str, Local>>,
}

impl<'scope> Frame<'scope> {
    fn new() -> Self {
        Self {
            root: HashMap::new(),
            first_nested: None,
            nested: Vec::new(),
        }
    }

    fn push_scope(&mut self) {
        if self.first_nested.is_none() {
            self.first_nested = Some(HashMap::new());
        } else {
            self.nested.push(HashMap::new());
        }
    }

    fn pop_scope(&mut self) {
        if self.nested.pop().is_none() {
            self.first_nested.take();
        }
    }

    fn current_scope(&mut self) -> &mut HashMap<&'scope str, Local> {
        if let Some(scope) = self.nested.last_mut() {
            scope
        } else if let Some(scope) = self.first_nested.as_mut() {
            scope
        } else {
            &mut self.root
        }
    }

    fn contains(&self, name: &str) -> bool {
        self.root.contains_key(name)
            || self
                .first_nested
                .as_ref()
                .is_some_and(|scope| scope.contains_key(name))
            || self.nested.iter().any(|scope| scope.contains_key(name))
    }

    fn declare(
        &mut self,
        name: &'scope str,
        ty: Type,
        value: Option<Value>,
        span: Span,
    ) -> Result<(), RunError> {
        if self.contains(name) {
            return Err(Machine::error(
                span,
                format!("duplicate local variable {name}"),
            ));
        }
        let value = value
            .map(|value| coerce(value, ty, span))
            .transpose()
            .map_err(|_| {
                Machine::error(span, format!("initializer for {name} has the wrong type"))
            })?;
        self.current_scope().insert(name, Local { ty, value });
        Ok(())
    }

    fn get(&self, name: &str, span: Span) -> Result<Value, RunError> {
        self.get_name(name, span, false)
    }

    fn get_name(&self, name: &str, span: Span, allow_color: bool) -> Result<Value, RunError> {
        let local = self
            .nested
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .or_else(|| self.first_nested.as_ref().and_then(|scope| scope.get(name)))
            .or_else(|| self.root.get(name));
        match local {
            Some(local) => local.value.clone().ok_or_else(|| {
                Machine::error(span, format!("local variable {name} is uninitialized"))
            }),
            None => allow_color
                .then(|| Color::from_name(name))
                .flatten()
                .map(Value::Color)
                .ok_or_else(|| Machine::error(span, format!("unknown local variable {name}"))),
        }
    }

    fn set(
        &mut self,
        name: &str,
        value: Value,
        compound: bool,
        span: Span,
    ) -> Result<(), RunError> {
        let local = self
            .nested
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(name))
            .or_else(|| {
                self.first_nested
                    .as_mut()
                    .and_then(|scope| scope.get_mut(name))
            })
            .or_else(|| self.root.get_mut(name))
            .ok_or_else(|| Machine::error(span, format!("unknown local variable {name}")))?;
        let value = match (local.ty, value, compound) {
            (Type::Integer, Value::Real(value), true) => Value::Integer(i64::from(value as i32)),
            (_, value, _) => value,
        };
        local.value = Some(coerce(value, local.ty, span).map_err(|_| {
            Machine::error(span, format!("assignment to {name} has the wrong type"))
        })?);
        Ok(())
    }
}

enum Flow {
    Continue,
    Return(Option<Value>),
}

struct Machine<'a> {
    program: &'a Program,
    steps: usize,
    call_depth: usize,
}

mod actions;
mod calls;
mod expressions;
mod operators;
mod statements;
mod validation;

use operators::coerce;
pub(super) use operators::is_builtin;

impl<'a> Machine<'a> {
    fn new(program: &'a Program) -> Self {
        Self {
            program,
            steps: 0,
            call_depth: 0,
        }
    }

    fn error(span: Span, message: impl Into<String>) -> RunError {
        RunError::Runtime(RuntimeError {
            span,
            message: message.into(),
        })
    }

    fn tick(&mut self, span: Span) -> Result<(), RunError> {
        self.steps += 1;
        if self.steps > 1_000_000 {
            return Err(Self::error(
                span,
                "execution exceeded the one-million-step limit",
            ));
        }
        Ok(())
    }
}
