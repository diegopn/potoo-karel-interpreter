use super::*;

pub(in crate::implementation) fn is_builtin(name: &str) -> bool {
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

pub(super) fn coerce(value: Value, expected: Type, span: Span) -> Result<Value, RunError> {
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

pub(super) fn arithmetic(
    operator: &str,
    left: Value,
    right: Value,
    span: Span,
) -> Result<Value, RunError> {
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
                "/" => left / right,
                "%" => left % right,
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
                Ok(Value::Real(value))
            }
        }
    }
}

pub(super) fn binary(
    operator: &str,
    left: Value,
    right: Value,
    span: Span,
) -> Result<Value, RunError> {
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
            if left.value_type() == Type::Void
                || right.value_type() == Type::Void
                || (left.value_type() != right.value_type()
                    && !(matches!(left, Value::Integer(_) | Value::Real(_))
                        && matches!(right, Value::Integer(_) | Value::Real(_))))
            {
                return Err(Machine::error(span, "incompatible equality operands"));
            }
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
