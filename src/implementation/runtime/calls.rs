use super::super::syntax::Method;
use super::*;

impl<'a> Machine<'a> {
    pub(super) fn invoke(
        &mut self,
        name: &str,
        arguments: &[Value],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        if self.call_depth >= 64 {
            return Err(Self::error(span, "method call depth exceeds 64"));
        }
        let method = self
            .program
            .methods
            .get(name)
            .cloned()
            .ok_or_else(|| Self::error(span, format!("unknown method {name}")))?;
        self.invoke_method(&method, arguments, span, host)
    }

    fn invoke_method(
        &mut self,
        method: &Method,
        arguments: &[Value],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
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
        if self.call_depth >= 64 {
            return Err(Self::error(span, "method call depth exceeds 64"));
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

    pub(super) fn call(
        &mut self,
        name: &str,
        arguments: &[Value],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        if !self.program.super_karel && matches!(name, "turnRight" | "turnAround") {
            let method =
                self.program.methods.get(name).cloned().ok_or_else(|| {
                    Self::error(span, format!("unknown command or method {name}"))
                })?;
            return self.invoke_method(&method, arguments, span, host);
        }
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
                Ok(Value::Boolean(match probability {
                    0.0 => false,
                    1.0 => true,
                    _ => host.random(probability),
                }))
            }
            _ => {
                let method = self.program.methods.get(name).cloned().ok_or_else(|| {
                    Self::error(span, format!("unknown command or method {name}"))
                })?;
                self.invoke_method(&method, arguments, span, host)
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
