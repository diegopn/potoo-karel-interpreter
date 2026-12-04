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

struct Frame {
    scopes: Vec<HashMap<String, Local>>,
}

impl Frame {
    fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(
        &mut self,
        name: &str,
        ty: Type,
        value: Option<Value>,
        span: Span,
    ) -> Result<(), RunError> {
        let scope = self.scopes.last_mut().expect("a frame always has a scope");
        if scope.contains_key(name) {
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
        scope.insert(name.to_owned(), Local { ty, value });
        Ok(())
    }

    fn get(&self, name: &str, span: Span) -> Result<Value, RunError> {
        for scope in self.scopes.iter().rev() {
            if let Some(local) = scope.get(name) {
                return local.value.clone().ok_or_else(|| {
                    Machine::error(span, format!("local variable {name} is uninitialized"))
                });
            }
        }
        Err(Machine::error(
            span,
            format!("unknown local variable {name}"),
        ))
    }

    fn set(&mut self, name: &str, value: Value, span: Span) -> Result<(), RunError> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(local) = scope.get_mut(name) {
                local.value = Some(coerce(value, local.ty, span).map_err(|_| {
                    Machine::error(span, format!("assignment to {name} has the wrong type"))
                })?);
                return Ok(());
            }
        }
        Err(Machine::error(
            span,
            format!("unknown local variable {name}"),
        ))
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

    fn invoke(
        &mut self,
        name: &str,
        arguments: &[Value],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        if self.call_depth >= 256 {
            return Err(Self::error(span, "method call depth exceeds 256"));
        }
        let method = self
            .program
            .methods
            .get(name)
            .cloned()
            .ok_or_else(|| Self::error(span, format!("unknown method {name}")))?;
        if method.parameters.len() != arguments.len() {
            return Err(Self::error(
                span,
                format!(
                    "{} expects {} argument(s), received {}",
                    method.name,
                    method.parameters.len(),
                    arguments.len()
                ),
            ));
        }
        let mut frame = Frame::new();
        for (parameter, value) in method.parameters.iter().zip(arguments) {
            let value = coerce(value.clone(), parameter.ty, parameter.span).map_err(|_| {
                Self::error(
                    parameter.span,
                    format!("argument for {} has the wrong type", parameter.name),
                )
            })?;
            frame.declare(&parameter.name, parameter.ty, Some(value), parameter.span)?;
        }
        self.call_depth += 1;
        let execution = self.statement(&method.body, &mut frame, host);
        self.call_depth -= 1;
        match (method.result, execution?) {
            (Type::Void, Flow::Continue | Flow::Return(None)) => Ok(Value::Unit),
            (Type::Void, Flow::Return(Some(_))) => Err(Self::error(
                method.span,
                format!("void method {} cannot return a value", method.name),
            )),
            (expected, Flow::Return(Some(value))) => coerce(value, expected, method.span),
            (_, Flow::Continue | Flow::Return(None)) => Err(Self::error(
                method.span,
                format!("method {} did not return a value", method.name),
            )),
        }
    }

    fn statement(
        &mut self,
        statement: &Statement,
        frame: &mut Frame,
        host: &mut impl Host,
    ) -> Result<Flow, RunError> {
        let span = match statement {
            Statement::Block(_, span)
            | Statement::Variable { span, .. }
            | Statement::Assign { span, .. }
            | Statement::Expression(_, span)
            | Statement::If { span, .. }
            | Statement::While { span, .. }
            | Statement::For { span, .. }
            | Statement::Return(_, span)
            | Statement::Empty(span) => *span,
        };
        self.tick(span)?;
        match statement {
            Statement::Block(statements, _) => {
                frame.push_scope();
                let result = self.block(statements, frame, host);
                frame.pop_scope();
                result
            }
            Statement::Variable {
                name,
                ty,
                initializer,
                span,
            } => {
                let value = initializer
                    .as_ref()
                    .map(|expression| self.expression(expression, frame, host))
                    .transpose()?;
                frame.declare(name, *ty, value, *span)?;
                Ok(Flow::Continue)
            }
            Statement::Assign {
                name,
                operator,
                value,
                span,
            } => {
                let right = self.expression(value, frame, host)?;
                let result = if operator == "=" {
                    right
                } else {
                    let left = frame.get(name, *span)?;
                    let normalized = if operator == "++" || operator == "--" {
                        if operator == "++" { "+" } else { "-" }
                    } else {
                        &operator[..operator.len() - 1]
                    };
                    arithmetic(normalized, left, right, *span)?
                };
                frame.set(name, result, *span)?;
                Ok(Flow::Continue)
            }
            Statement::Expression(expression, _) => {
                self.expression(expression, frame, host)?;
                Ok(Flow::Continue)
            }
            Statement::If {
                condition, yes, no, ..
            } => {
                let condition_value = self.expression(condition, frame, host)?;
                if Self::boolean(condition_value, condition.span())? {
                    self.statement(yes, frame, host)
                } else if let Some(no) = no {
                    self.statement(no, frame, host)
                } else {
                    Ok(Flow::Continue)
                }
            }
            Statement::While {
                condition,
                body,
                span,
            } => {
                loop {
                    let condition_value = self.expression(condition, frame, host)?;
                    if !Self::boolean(condition_value, condition.span())? {
                        break;
                    }
                    self.tick(*span)?;
                    if let flow @ Flow::Return(_) = self.statement(body, frame, host)? {
                        return Ok(flow);
                    }
                }
                Ok(Flow::Continue)
            }
            Statement::For {
                initializer,
                condition,
                update,
                body,
                span,
            } => self.for_loop(initializer, condition, update, body, *span, frame, host),
            Statement::Return(value, span) => {
                let value = value
                    .as_ref()
                    .map(|expression| self.expression(expression, frame, host))
                    .transpose()?;
                if let Some(value) = &value
                    && value.value_type() == Type::Void
                {
                    return Err(Self::error(*span, "cannot return a void expression"));
                }
                Ok(Flow::Return(value))
            }
            Statement::Empty(_) => Ok(Flow::Continue),
        }
    }

    fn block(
        &mut self,
        statements: &[Statement],
        frame: &mut Frame,
        host: &mut impl Host,
    ) -> Result<Flow, RunError> {
        for statement in statements {
            match self.statement(statement, frame, host)? {
                Flow::Continue => {}
                flow @ Flow::Return(_) => return Ok(flow),
            }
        }
        Ok(Flow::Continue)
    }

    fn for_loop(
        &mut self,
        initializer: &Option<Box<Statement>>,
        condition: &Option<Expression>,
        update: &Option<Box<Statement>>,
        body: &Statement,
        span: Span,
        frame: &mut Frame,
        host: &mut impl Host,
    ) -> Result<Flow, RunError> {
        frame.push_scope();
        let result = (|| {
            if let Some(initializer) = initializer
                && let Flow::Return(value) = self.statement(initializer, frame, host)?
            {
                return Ok(Flow::Return(value));
            }
            loop {
                if let Some(condition) = condition
                    && !Self::boolean(self.expression(condition, frame, host)?, condition.span())?
                {
                    break;
                }
                self.tick(span)?;
                if let flow @ Flow::Return(_) = self.statement(body, frame, host)? {
                    return Ok(flow);
                }
                if let Some(update) = update
                    && let Flow::Return(value) = self.statement(update, frame, host)?
                {
                    return Ok(Flow::Return(value));
                }
            }
            Ok(Flow::Continue)
        })();
        frame.pop_scope();
        result
    }

    fn expression(
        &mut self,
        expression: &Expression,
        frame: &mut Frame,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        match expression {
            Expression::Integer(value, _) => Ok(Value::Integer(*value)),
            Expression::Real(value, _) => Ok(Value::Real(*value)),
            Expression::Boolean(value, _) => Ok(Value::Boolean(*value)),
            Expression::Color(value, _) => Ok(Value::Color(*value)),
            Expression::Name(name, span) => frame.get(name, *span),
            Expression::Call(name, arguments, span) => {
                let mut values = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    values.push(self.expression(argument, frame, host)?);
                }
                self.call(name, &values, *span, host)
            }
            Expression::Unary {
                operator,
                value,
                span,
            } => {
                let value = self.expression(value, frame, host)?;
                match (operator.as_str(), value) {
                    ("!", Value::Boolean(value)) => Ok(Value::Boolean(!value)),
                    ("-", Value::Integer(value)) => {
                        Ok(Value::Integer(i64::from((value as i32).wrapping_neg())))
                    }
                    ("-", Value::Real(value)) => finite_real(-value, *span),
                    ("+", value @ (Value::Integer(_) | Value::Real(_))) => Ok(value),
                    ("!", _) => Err(Self::error(*span, "`!` requires a boolean value")),
                    ("-" | "+", _) => Err(Self::error(*span, "unary sign requires a number")),
                    _ => Err(Self::error(*span, "unsupported unary operator")),
                }
            }
            Expression::Binary {
                operator,
                left,
                right,
                span,
            } => {
                let left = self.expression(left, frame, host)?;
                if operator == "&&" {
                    let left_boolean = match &left {
                        Value::Boolean(value) => *value,
                        _ => return Err(Self::error(*span, "condition must have boolean type")),
                    };
                    if !left_boolean {
                        return Ok(Value::Boolean(false));
                    }
                }
                if operator == "||" {
                    let left_boolean = match &left {
                        Value::Boolean(value) => *value,
                        _ => return Err(Self::error(*span, "condition must have boolean type")),
                    };
                    if left_boolean {
                        return Ok(Value::Boolean(true));
                    }
                }
                let right = self.expression(right, frame, host)?;
                binary(operator, left, right, *span)
            }
        }
    }

    fn boolean(value: Value, span: Span) -> Result<bool, RunError> {
        match value {
            Value::Boolean(value) => Ok(value),
            _ => Err(Self::error(span, "condition must have boolean type")),
        }
    }

    fn call(
        &mut self,
        name: &str,
        arguments: &[Value],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        if let Some(condition) = self.condition(name, arguments, span, host)? {
            return Ok(Value::Boolean(condition));
        }
        match name {
            "move" => {
                require_arity(name, arguments, 0, span)?;
                self.move_robot(span, host)?;
                Ok(Value::Unit)
            }
            "turnLeft" => {
                require_arity(name, arguments, 0, span)?;
                self.turn(false, span, host)?;
                Ok(Value::Unit)
            }
            "putBeeper" => {
                require_arity(name, arguments, 0, span)?;
                self.put_beeper(span, host)?;
                Ok(Value::Unit)
            }
            "pickBeeper" => {
                require_arity(name, arguments, 0, span)?;
                self.pick_beeper(span, host)?;
                Ok(Value::Unit)
            }
            "turnRight" | "turnAround" | "paintCorner" => {
                if !self.program.super_karel {
                    return Err(Self::error(span, format!("{name} requires SuperKarel")));
                }
                match name {
                    "turnRight" => {
                        require_arity(name, arguments, 0, span)?;
                        self.turn(true, span, host)?;
                        Ok(Value::Unit)
                    }
                    "turnAround" => {
                        require_arity(name, arguments, 0, span)?;
                        self.turn(false, span, host)?;
                        self.turn(false, span, host)?;
                        Ok(Value::Unit)
                    }
                    "paintCorner" => {
                        require_arity(name, arguments, 1, span)?;
                        let Value::Color(color) = &arguments[0] else {
                            return Err(Self::error(span, "paintCorner expects a Color"));
                        };
                        let color = *color;
                        let position = host.world().robot;
                        host.world()
                            .set_corner_color(position, (color != Color::NoColor).then_some(color))
                            .map_err(|error| Self::error(span, error.message))?;
                        self.event(
                            host,
                            WorldEvent::Painted {
                                position,
                                color: (color != Color::NoColor).then_some(color),
                            },
                            span,
                        )?;
                        Ok(Value::Unit)
                    }
                    _ => unreachable!(),
                }
            }
            "random" => {
                if !self.program.super_karel {
                    return Err(Self::error(span, "random requires SuperKarel"));
                }
                let probability = match arguments {
                    [] => 0.5,
                    [Value::Real(probability)] => *probability,
                    [Value::Integer(probability)] => *probability as f64,
                    _ => {
                        return Err(Self::error(
                            span,
                            "random expects zero or one numeric argument",
                        ));
                    }
                };
                if !(0.0..=1.0).contains(&probability) {
                    return Err(Self::error(
                        span,
                        "random probability must be between 0 and 1",
                    ));
                }
                Ok(Value::Boolean(host.random(probability)))
            }
            _ => {
                let method = self.program.methods.get(name).cloned().ok_or_else(|| {
                    Self::error(span, format!("unknown command or method {name}"))
                })?;
                if method.parameters.len() != arguments.len() {
                    return Err(Self::error(
                        span,
                        format!(
                            "{} expects {} argument(s), received {}",
                            method.name,
                            method.parameters.len(),
                            arguments.len()
                        ),
                    ));
                }
                self.invoke(name, arguments, span, host)
            }
        }
    }

    fn condition(
        &self,
        name: &str,
        arguments: &[Value],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Option<bool>, RunError> {
        let world = host.world();
        let value = match name {
            "frontIsClear" => Some(world.front_is_clear()),
            "frontIsBlocked" => Some(!world.front_is_clear()),
            "leftIsClear" => Some(world.left_is_clear()),
            "leftIsBlocked" => Some(!world.left_is_clear()),
            "rightIsClear" => Some(world.right_is_clear()),
            "rightIsBlocked" => Some(!world.right_is_clear()),
            "beepersPresent" => Some(world.beepers_at(world.robot) > 0),
            "noBeepersPresent" => Some(world.beepers_at(world.robot) == 0),
            "beepersInBag" => Some(world.beeper_bag.is_none_or(|count| count > 0)),
            "noBeepersInBag" => Some(world.beeper_bag == Some(0)),
            "facingNorth" => Some(world.direction == Direction::North),
            "facingSouth" => Some(world.direction == Direction::South),
            "facingEast" => Some(world.direction == Direction::East),
            "facingWest" => Some(world.direction == Direction::West),
            "notFacingNorth" => Some(world.direction != Direction::North),
            "notFacingSouth" => Some(world.direction != Direction::South),
            "notFacingEast" => Some(world.direction != Direction::East),
            "notFacingWest" => Some(world.direction != Direction::West),
            "cornerColorIs" => {
                if !self.program.super_karel {
                    return Err(Self::error(span, "cornerColorIs requires SuperKarel"));
                }
                require_arity(name, arguments, 1, span)?;
                let Value::Color(color) = &arguments[0] else {
                    return Err(Self::error(span, "cornerColorIs expects a Color"));
                };
                let color = *color;
                Some(if color == Color::NoColor {
                    world.color_at(world.robot).is_none()
                } else {
                    world.color_at(world.robot) == Some(color)
                })
            }
            _ => None,
        };
        if value.is_some() {
            require_arity(
                name,
                arguments,
                if name == "cornerColorIs" { 1 } else { 0 },
                span,
            )?;
        }
        Ok(value)
    }

    fn move_robot(&mut self, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        let world = host.world();
        if !world.front_is_clear() {
            return Err(Self::error(span, "Karel cannot move through a wall"));
        }
        let from = world.robot;
        let direction = world.direction;
        let to = World::neighbor(from, direction)
            .ok_or_else(|| Self::error(span, "Karel cannot move outside the world"))?;
        world.robot = to;
        self.event(host, WorldEvent::Moved { from, to }, span)
    }

    fn turn(&mut self, right: bool, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        let world = host.world();
        world.direction = if right {
            world.direction.right()
        } else {
            world.direction.left()
        };
        let direction = world.direction;
        self.event(host, WorldEvent::Turned { direction }, span)
    }

    fn put_beeper(&mut self, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        let world = host.world();
        if world.beeper_bag == Some(0) {
            return Err(Self::error(span, "Karel's beeper bag is empty"));
        }
        let position = world.robot;
        let current = world.beepers_at(position);
        let next = current
            .checked_add(1)
            .ok_or_else(|| Self::error(span, "beeper pile count overflowed"))?;
        if let Some(bag) = &mut world.beeper_bag {
            *bag -= 1;
        }
        world.beepers.insert(position, next);
        self.event(host, WorldEvent::PutBeeper { position }, span)
    }

    fn pick_beeper(&mut self, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        let world = host.world();
        let position = world.robot;
        let current = world.beepers_at(position);
        if current == 0 {
            return Err(Self::error(span, "there is no beeper on this corner"));
        }
        let bag = world.beeper_bag.unwrap_or(0);
        let next_bag = if world.beeper_bag.is_some() {
            Some(
                bag.checked_add(1)
                    .ok_or_else(|| Self::error(span, "Karel's beeper bag count overflowed"))?,
            )
        } else {
            None
        };
        if current == 1 {
            world.beepers.remove(&position);
        } else {
            world.beepers.insert(position, current - 1);
        }
        world.beeper_bag = next_bag;
        self.event(host, WorldEvent::PickedBeeper { position }, span)
    }

    fn event(&self, host: &mut impl Host, event: WorldEvent, span: Span) -> Result<(), RunError> {
        host.on_event(event)
            .map_err(|message| Self::error(span, format!("world event handler failed: {message}")))
    }
}

fn is_builtin(name: &str) -> bool {
    matches!(
        name,
        "move"
            | "turnLeft"
            | "turnRight"
            | "turnAround"
            | "putBeeper"
            | "pickBeeper"
            | "frontIsClear"
            | "frontIsBlocked"
            | "leftIsClear"
            | "leftIsBlocked"
            | "rightIsClear"
            | "rightIsBlocked"
            | "beepersPresent"
            | "noBeepersPresent"
            | "beepersInBag"
            | "noBeepersInBag"
            | "facingNorth"
            | "facingSouth"
            | "facingEast"
            | "facingWest"
            | "notFacingNorth"
            | "notFacingSouth"
            | "notFacingEast"
            | "notFacingWest"
            | "random"
            | "paintCorner"
            | "cornerColorIs"
    )
}

fn require_arity(
    name: &str,
    arguments: &[Value],
    expected: usize,
    span: Span,
) -> Result<(), RunError> {
    if arguments.len() == expected {
        Ok(())
    } else {
        Err(Machine::error(
            span,
            format!(
                "{name} expects {expected} argument(s), received {}",
                arguments.len()
            ),
        ))
    }
}

fn finite_real(value: f64, span: Span) -> Result<Value, RunError> {
    if value.is_finite() {
        Ok(Value::Real(value))
    } else {
        Err(Machine::error(span, "numeric result is not finite"))
    }
}

fn coerce(value: Value, expected: Type, span: Span) -> Result<Value, RunError> {
    match (expected, value) {
        (Type::Real, Value::Integer(value)) => Ok(Value::Real(value as f64)),
        (expected, value) if expected == value.value_type() => Ok(value),
        _ => Err(Machine::error(span, "value has the wrong type")),
    }
}

fn numeric(value: Value, span: Span) -> Result<(f64, bool), RunError> {
    match value {
        Value::Integer(value) => Ok((value as f64, true)),
        Value::Real(value) => Ok((value, false)),
        _ => Err(Machine::error(span, "numeric value required")),
    }
}

fn arithmetic(operator: &str, left: Value, right: Value, span: Span) -> Result<Value, RunError> {
    match (operator, &left, &right) {
        ("+", Value::Integer(left), Value::Integer(right)) => Ok(Value::Integer(i64::from(
            (*left as i32).wrapping_add(*right as i32),
        ))),
        ("-", Value::Integer(left), Value::Integer(right)) => Ok(Value::Integer(i64::from(
            (*left as i32).wrapping_sub(*right as i32),
        ))),
        ("*", Value::Integer(left), Value::Integer(right)) => Ok(Value::Integer(i64::from(
            (*left as i32).wrapping_mul(*right as i32),
        ))),
        ("/", Value::Integer(left), Value::Integer(right)) => {
            let (left, right) = (*left as i32, *right as i32);
            if right == 0 {
                Err(Machine::error(span, "integer division by zero"))
            } else if left == i32::MIN && right == -1 {
                Ok(Value::Integer(i64::from(i32::MIN)))
            } else {
                Ok(Value::Integer(i64::from(left / right)))
            }
        }
        ("%", Value::Integer(left), Value::Integer(right)) => {
            let (left, right) = (*left as i32, *right as i32);
            if right == 0 {
                Err(Machine::error(span, "integer remainder by zero"))
            } else if left == i32::MIN && right == -1 {
                Ok(Value::Integer(0))
            } else {
                Ok(Value::Integer(i64::from(left % right)))
            }
        }
        _ => {
            let (left, left_integer) = numeric(left, span)?;
            let (right, right_integer) = numeric(right, span)?;
            let value = match operator {
                "+" => left + right,
                "-" => left - right,
                "*" => left * right,
                "/" if right != 0.0 => left / right,
                "/" => return Err(Machine::error(span, "division by zero")),
                "%" if right != 0.0 => left % right,
                "%" => return Err(Machine::error(span, "remainder by zero")),
                _ => {
                    return Err(Machine::error(
                        span,
                        format!("unknown arithmetic operator {operator}"),
                    ));
                }
            };
            if left_integer && right_integer && operator != "/" && operator != "%" {
                if value < i64::MIN as f64 || value >= i64::MAX as f64 {
                    return Err(Machine::error(span, "integer arithmetic overflowed"));
                }
                Ok(Value::Integer(value as i64))
            } else {
                finite_real(value, span)
            }
        }
    }
}

fn binary(operator: &str, left: Value, right: Value, span: Span) -> Result<Value, RunError> {
    match operator {
        "&&" | "||" => {
            let (Value::Boolean(left), Value::Boolean(right)) = (left, right) else {
                return Err(Machine::error(span, "logical operators require booleans"));
            };
            Ok(Value::Boolean(if operator == "&&" {
                left && right
            } else {
                left || right
            }))
        }
        "==" | "!=" => {
            let equal = match (&left, &right) {
                (Value::Integer(left), Value::Real(right)) => (*left as f64) == *right,
                (Value::Real(left), Value::Integer(right)) => *left == (*right as f64),
                _ => left == right,
            };
            Ok(Value::Boolean(if operator == "==" {
                equal
            } else {
                !equal
            }))
        }
        "<" | "<=" | ">" | ">=" => {
            let (left, _) = numeric(left, span)?;
            let (right, _) = numeric(right, span)?;
            let result = match operator {
                "<" => left < right,
                "<=" => left <= right,
                ">" => left > right,
                ">=" => left >= right,
                _ => unreachable!(),
            };
            Ok(Value::Boolean(result))
        }
        "+" | "-" | "*" | "/" | "%" => arithmetic(operator, left, right, span),
        _ => Err(Machine::error(
            span,
            format!("unknown binary operator {operator}"),
        )),
    }
}
