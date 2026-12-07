use super::operators::{binary, finite_real};
use super::*;

impl<'a> Machine<'a> {
    pub(super) fn expression(
        &mut self,
        expression: &Expression,
        frame: &mut Frame<'_>,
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

    pub(super) fn boolean(value: Value, span: Span) -> Result<bool, RunError> {
        match value {
            Value::Boolean(value) => Ok(value),
            _ => Err(Self::error(span, "condition must have boolean type")),
        }
    }
}
