use crate::ast::{self as parsed, TypeSyntax};
use crate::typed_ast::*;
use crate::utils::*;

/// Consume parsed syntax and produce nodes whose expression types are resolved.
pub fn typecheck(commands: Vec<parsed::Command<'_>>) -> Result<Vec<Command<'_>>, TypeError> {
    let mut environment = TypeEnvironment::new();
    populate_built_ins(&mut environment);
    commands
        .into_iter()
        .map(|command| typecheck_command(command, &mut environment))
        .collect()
}

fn populate_built_ins(environment: &mut TypeEnvironment<'_>) {
    // RGBA struct type
    let rgba = Type::Struct {
        name: "rgba",
        elements: vec![
            ("r", Type::Float),
            ("g", Type::Float),
            ("b", Type::Float),
            ("a", Type::Float),
        ],
    };

    // Argnum and args
    let argnum = Type::Int;
    let args = Type::Array {
        element_type: Box::new(Type::Int),
        rank: 1,
    };

    // Function types
    let one_float_to_float = Type::Function {
        param_types: vec![Type::Float],
        return_type: Box::new(Type::Float),
    };

    let two_floats_to_float = Type::Function {
        param_types: vec![Type::Float, Type::Float],
        return_type: Box::new(Type::Float),
    };

    let to_float = Type::Function {
        param_types: vec![Type::Int],
        return_type: Box::new(Type::Float),
    };

    let to_int = Type::Function {
        param_types: vec![Type::Float],
        return_type: Box::new(Type::Int),
    };

    // Add to environment
    let _ = environment.add_identifier("rgba", rgba, Position::new(0, 0));
    let _ = environment.add_identifier("argnum", argnum, Position::new(0, 0));
    let _ = environment.add_identifier("args", args, Position::new(0, 0));

    for name in &[
        "float", "sqrt", "exp", "sin", "cos", "tan", "asin", "acos", "atan", "log",
    ] {
        let _ = environment.add_identifier(name, one_float_to_float.clone(), Position::new(0, 0));
    }

    for name in &["pow", "atan2"] {
        let _ = environment.add_identifier(name, two_floats_to_float.clone(), Position::new(0, 0));
    }

    let _ = environment.add_identifier("to_float", to_float, Position::new(0, 0));
    let _ = environment.add_identifier("to_int", to_int, Position::new(0, 0));
}

fn bind_lvalue<'a>(
    lvalue: &LValue<'a>,
    typ: Type<'a>,
    environment: &mut TypeEnvironment<'a>,
) -> Result<(), TypeError> {
    match &lvalue.node {
        LValueType::Array { indices } => {
            // Add the identifier with the type
            environment.add_identifier(lvalue.name, typ.clone(), lvalue.position)?;

            // Check if the type is an array with matching rank
            if let Type::Array {
                element_type: _,
                rank,
            } = &typ
            {
                if *rank != indices.len() {
                    return Err(TypeError::new(
                        format!(
                            "Rank of array lvalue ({}) does not match right hand side ({})",
                            indices.len(),
                            rank
                        ),
                        lvalue.position,
                    ));
                }
            } else {
                return Err(TypeError::new(
                    "Incorrect type for array lvalue".to_string(),
                    lvalue.position,
                ));
            }

            // Bind index variables as integers
            for &index in indices {
                environment.add_identifier(index, Type::Int, lvalue.position)?;
            }

            Ok(())
        }
        LValueType::Variable => environment.add_identifier(lvalue.name, typ, lvalue.position),
    }
}

fn resolve_type<'a>(
    typ: TypeSyntax<'a>,
    environment: &TypeEnvironment<'a>,
    position: Position,
) -> Result<Type<'a>, TypeError> {
    Ok(match typ {
        TypeSyntax::Int => Type::Int,
        TypeSyntax::Float => Type::Float,
        TypeSyntax::Bool => Type::Bool,
        TypeSyntax::Void => Type::Void,
        TypeSyntax::Struct { name } => environment.get_identifier(position, name)?,
        TypeSyntax::Array { element_type, rank } => Type::Array {
            element_type: Box::new(resolve_type(*element_type, environment, position)?),
            rank,
        },
    })
}

fn types_equal(t1: &Type<'_>, t2: &Type<'_>) -> bool {
    match (t1, t2) {
        (Type::Int, Type::Int)
        | (Type::Float, Type::Float)
        | (Type::Bool, Type::Bool)
        | (Type::Void, Type::Void) => true,
        (
            Type::Array {
                element_type: e1,
                rank: r1,
            },
            Type::Array {
                element_type: e2,
                rank: r2,
            },
        ) => r1 == r2 && types_equal(e1, e2),
        (
            Type::Struct {
                name: n1,
                elements: _,
            },
            Type::Struct {
                name: n2,
                elements: _,
            },
        ) => n1 == n2,
        (
            Type::Function {
                param_types: p1,
                return_type: r1,
            },
            Type::Function {
                param_types: p2,
                return_type: r2,
            },
        ) => {
            p1.len() == p2.len()
                && p1.iter().zip(p2.iter()).all(|(t1, t2)| types_equal(t1, t2))
                && types_equal(r1, r2)
        }
        _ => false,
    }
}

fn typecheck_command<'a>(
    command: parsed::Command<'a>,
    environment: &mut TypeEnvironment<'a>,
) -> Result<Command<'a>, TypeError> {
    use parsed::CommandType as Parsed;
    let position = command.position;
    let node = match *command.node {
        Parsed::Read {
            source,
            destination,
        } => {
            let rgba = environment.get_identifier(position, "rgba")?;
            let image_type = Type::Array {
                element_type: Box::new(rgba),
                rank: 2,
            };
            bind_lvalue(&destination, image_type, environment)?;
            CommandType::Read {
                source,
                destination,
            }
        }
        Parsed::Write {
            source,
            destination,
        } => {
            let source = typecheck_expression(source, environment)?;
            let is_rgba_array = matches!(
                &source.resolved_type,
                Type::Array { element_type, rank: 2 }
                    if matches!(element_type.as_ref(), Type::Struct { name: "rgba", .. })
            );
            if !is_rgba_array {
                return Err(TypeError::new(
                    "Expression for write needs to be rgba[,]".into(),
                    position,
                ));
            }
            CommandType::Write {
                source,
                destination,
            }
        }
        Parsed::Let { variable, rvalue } => {
            let rvalue = typecheck_expression(rvalue, environment)?;
            bind_lvalue(&variable, rvalue.resolved_type.clone(), environment)?;
            CommandType::Let { variable, rvalue }
        }
        Parsed::Assert { condition, message } => {
            let condition = typecheck_condition(condition, environment)?;
            CommandType::Assert { condition, message }
        }
        Parsed::Print { message } => CommandType::Print { message },
        Parsed::Show { expression } => CommandType::Show {
            expression: typecheck_expression(expression, environment)?,
        },
        Parsed::Time { command } => CommandType::Time {
            command: typecheck_command(command, environment)?,
        },
        Parsed::Struct { name, elements } => {
            let mut resolved_elements = Vec::with_capacity(elements.len());
            for (element_name, element_type) in elements {
                if resolved_elements
                    .iter()
                    .any(|(name, _)| *name == element_name)
                {
                    return Err(TypeError::new(
                        format!("Duplicate field name {} in struct", element_name),
                        position,
                    ));
                }
                let element_type = resolve_type(element_type, environment, position)?;
                resolved_elements.push((element_name, element_type));
            }
            environment.add_identifier(
                name,
                Type::Struct {
                    name,
                    elements: resolved_elements.clone(),
                },
                position,
            )?;
            CommandType::Struct {
                name,
                elements: resolved_elements,
            }
        }
        Parsed::Function {
            name,
            parameters,
            return_type,
            statements,
        } => {
            let return_type = resolve_type(return_type, environment, position)?;
            let parameters = parameters
                .into_iter()
                .map(|(param, typ)| {
                    let typ = resolve_type(typ, environment, param.position)?;
                    Ok((param, typ))
                })
                .collect::<Result<Vec<_>, TypeError>>()?;

            // Register the resolved signature before the body to allow recursion.
            environment.add_identifier(
                name,
                Type::Function {
                    param_types: parameters.iter().map(|(_, typ)| typ.clone()).collect(),
                    return_type: Box::new(return_type.clone()),
                },
                position,
            )?;

            let (statements, has_return) = environment.with_scope(|environment| {
                for (param, typ) in &parameters {
                    bind_lvalue(param, typ.clone(), environment)?;
                }
                let statements = statements
                    .into_iter()
                    .map(|statement| typecheck_statement(statement, &return_type, environment))
                    .collect::<Result<Vec<_>, _>>()?;
                let has_return = statements
                    .iter()
                    .any(|statement| matches!(statement.node, StatementType::Return { .. }));
                if !has_return && !types_equal(&return_type, &Type::Void) {
                    return Err(TypeError::new(
                        "Implicit return type (void) does not match return type of function".into(),
                        position,
                    ));
                }
                Ok((statements, has_return))
            })?;
            CommandType::Function {
                name,
                parameters,
                return_type,
                statements,
                has_return,
            }
        }
    };
    Ok(Command {
        node: Box::new(node),
    })
}

fn typecheck_statement<'a>(
    statement: parsed::Statement<'a>,
    return_type: &Type<'a>,
    environment: &mut TypeEnvironment<'a>,
) -> Result<Statement<'a>, TypeError> {
    use parsed::StatementType as Parsed;
    let node = match statement.node {
        Parsed::Let { variable, rvalue } => {
            let rvalue = typecheck_expression(rvalue, environment)?;
            bind_lvalue(&variable, rvalue.resolved_type.clone(), environment)?;
            StatementType::Let { variable, rvalue }
        }
        Parsed::Assert { condition, message } => {
            let condition = typecheck_condition(condition, environment)?;
            StatementType::Assert { condition, message }
        }
        Parsed::Return { value } => {
            let value = typecheck_expression(value, environment)?;
            if !types_equal(return_type, &value.resolved_type) {
                return Err(TypeError::new(
                    "Type of expression does not match return type of function".into(),
                    value.position,
                ));
            }
            StatementType::Return { value }
        }
    };
    Ok(Statement { node })
}

fn typecheck_condition<'a>(
    condition: parsed::Expression<'a>,
    environment: &mut TypeEnvironment<'a>,
) -> Result<Expression<'a>, TypeError> {
    let condition = typecheck_expression(condition, environment)?;
    if !matches!(condition.resolved_type, Type::Bool) {
        return Err(TypeError::new(
            "Asserted expression must be boolean".into(),
            condition.position,
        ));
    }
    Ok(condition)
}

fn typecheck_expression<'a>(
    expression: parsed::Expression<'a>,
    environment: &mut TypeEnvironment<'a>,
) -> Result<Expression<'a>, TypeError> {
    use parsed::ExpressionType as Parsed;
    let position = expression.position;
    let (node, resolved_type) = match *expression.node {
        Parsed::Int { value } => (ExpressionType::Int { value }, Type::Int),
        Parsed::Float { value } => (ExpressionType::Float { value }, Type::Float),
        Parsed::True => (ExpressionType::True, Type::Bool),
        Parsed::False => (ExpressionType::False, Type::Bool),
        Parsed::Void => (ExpressionType::Void, Type::Void),
        Parsed::Variable { name } => {
            let typ = environment.get_identifier(position, name)?;
            if matches!(typ, Type::Function { .. }) {
                return Err(TypeError::new(
                    format!("Name {} is not defined as a variable", name),
                    position,
                ));
            }
            (ExpressionType::Variable { name }, typ)
        }
        Parsed::ArrayLiteral { elements } => {
            let mut elements = elements.into_iter();
            let first = elements
                .next()
                .ok_or_else(|| TypeError::new("Array literal cannot be empty".into(), position))?;
            let first = typecheck_expression(first, environment)?;
            let element_type = first.resolved_type.clone();
            let mut typed_elements = vec![first];
            for (i, element) in elements.enumerate() {
                let element = typecheck_expression(element, environment)?;
                if !types_equal(&element_type, &element.resolved_type) {
                    return Err(TypeError::new(
                        format!("All elements of array literal must have the same type, element {} differs", i + 1),
                        position,
                    ));
                }
                typed_elements.push(element);
            }
            (
                ExpressionType::ArrayLiteral {
                    elements: typed_elements,
                },
                Type::Array {
                    element_type: Box::new(element_type),
                    rank: 1,
                },
            )
        }
        Parsed::ArrayIndex { array, indices } => {
            let array = typecheck_expression(array, environment)?;
            let Type::Array { element_type, rank } = &array.resolved_type else {
                return Err(TypeError::new(
                    "Expression is not an array and cannot be indexed".into(),
                    position,
                ));
            };
            if *rank != indices.len() {
                return Err(TypeError::new(
                    format!(
                        "Expected {} indices for array access got {}",
                        rank,
                        indices.len()
                    ),
                    position,
                ));
            }
            let element_type = element_type.as_ref().clone();
            let indices = indices
                .into_iter()
                .map(|index| {
                    let index = typecheck_expression(index, environment)?;
                    if !matches!(index.resolved_type, Type::Int) {
                        return Err(TypeError::new(
                            "Array indices must be integers".into(),
                            index.position,
                        ));
                    }
                    Ok(index)
                })
                .collect::<Result<Vec<_>, _>>()?;
            (ExpressionType::ArrayIndex { array, indices }, element_type)
        }
        Parsed::Dot {
            struct_variable,
            field,
        } => {
            let struct_variable = typecheck_expression(struct_variable, environment)?;
            let Type::Struct { elements, .. } = &struct_variable.resolved_type else {
                return Err(TypeError::new(
                    "Expression is not a struct and cannot be indexed into".into(),
                    position,
                ));
            };
            let field_type = elements
                .iter()
                .find(|(name, _)| *name == field)
                .map(|(_, typ)| typ.clone())
                .ok_or_else(|| {
                    TypeError::new(format!("Struct has no field named {}", field), position)
                })?;
            (
                ExpressionType::Dot {
                    struct_variable,
                    field,
                },
                field_type,
            )
        }
        Parsed::Call {
            function,
            arguments,
        } => {
            let function_type = environment.get_identifier(position, function)?;
            let Type::Function {
                param_types,
                return_type,
            } = function_type
            else {
                return Err(TypeError::new(
                    format!("{} is not a function", function),
                    position,
                ));
            };
            if param_types.len() != arguments.len() {
                return Err(TypeError::new(
                    format!("Incorrect number of parameters for function {}", function),
                    position,
                ));
            }
            let arguments = arguments
                .into_iter()
                .zip(&param_types)
                .enumerate()
                .map(|(i, (argument, param_type))| {
                    let argument = typecheck_expression(argument, environment)?;
                    if !types_equal(&argument.resolved_type, param_type) {
                        return Err(TypeError::new(
                            format!(
                                "Incorrect type of parameter {} for function {}",
                                i, function
                            ),
                            argument.position,
                        ));
                    }
                    Ok(argument)
                })
                .collect::<Result<Vec<_>, _>>()?;
            (
                ExpressionType::Call {
                    function,
                    arguments,
                },
                *return_type,
            )
        }
        Parsed::StructLiteral { name, fields } => {
            let typ = environment.get_identifier(position, name)?;
            let Type::Struct { elements, .. } = &typ else {
                return Err(TypeError::new(
                    format!("{} is not a struct type", name),
                    position,
                ));
            };
            if elements.len() != fields.len() {
                return Err(TypeError::new(
                    format!(
                        "Expected {} fields for struct literal got {}",
                        elements.len(),
                        fields.len()
                    ),
                    position,
                ));
            }
            let fields = fields
                .into_iter()
                .zip(elements)
                .map(|(field, (field_name, field_type))| {
                    let field = typecheck_expression(field, environment)?;
                    if !types_equal(&field.resolved_type, field_type) {
                        return Err(TypeError::new(
                            format!("Invalid type of element {} for type {}", field_name, name),
                            position,
                        ));
                    }
                    Ok(field)
                })
                .collect::<Result<Vec<_>, _>>()?;
            (ExpressionType::StructLiteral { name, fields }, typ)
        }
        Parsed::Unop {
            operator,
            expression,
        } => {
            let expression = typecheck_expression(expression, environment)?;
            let typ = expression.resolved_type.clone();
            (
                ExpressionType::Unop {
                    operator,
                    expression,
                },
                typ,
            )
        }
        Parsed::Binop {
            operator,
            left,
            right,
        } => {
            let left = typecheck_expression(left, environment)?;
            let right = typecheck_expression(right, environment)?;
            let typ = typecheck_binop(
                operator,
                &left.resolved_type,
                &right.resolved_type,
                position,
            )?;
            (
                ExpressionType::Binop {
                    operator,
                    left,
                    right,
                },
                typ,
            )
        }
        Parsed::If {
            condition,
            then_branch,
            else_branch,
        } => {
            let condition = typecheck_expression(condition, environment)?;
            if !matches!(condition.resolved_type, Type::Bool) {
                return Err(TypeError::new(
                    "Type of condition for if expression must be boolean".into(),
                    position,
                ));
            }
            let then_branch = typecheck_expression(then_branch, environment)?;
            let else_branch = typecheck_expression(else_branch, environment)?;
            if !types_equal(&then_branch.resolved_type, &else_branch.resolved_type) {
                return Err(TypeError::new(
                    "Type of both branches in if expression must match".into(),
                    position,
                ));
            }
            let typ = then_branch.resolved_type.clone();
            (
                ExpressionType::If {
                    condition,
                    then_branch,
                    else_branch,
                },
                typ,
            )
        }
        Parsed::ArrayLoop { range, body } => {
            if range.is_empty() {
                return Err(TypeError::new(
                    "Cannot make array of rank 0".into(),
                    position,
                ));
            }
            let (range, body) = typecheck_loop(range, body, environment)?;
            let typ = Type::Array {
                element_type: Box::new(body.resolved_type.clone()),
                rank: range.len(),
            };
            (ExpressionType::ArrayLoop { range, body }, typ)
        }
        Parsed::SumLoop { range, body } => {
            if range.is_empty() {
                return Err(TypeError::new(
                    "Cannot sum over array of rank 0".into(),
                    position,
                ));
            }
            let (range, body) = typecheck_loop(range, body, environment)?;
            if !matches!(body.resolved_type, Type::Int | Type::Float) {
                return Err(TypeError::new(
                    "Cannot sum over elements that are not int or float".into(),
                    body.position,
                ));
            }
            let typ = body.resolved_type.clone();
            (ExpressionType::SumLoop { range, body }, typ)
        }
    };
    Ok(Expression {
        position,
        node: Box::new(node),
        resolved_type,
    })
}

fn typecheck_binop<'a>(
    operator: &str,
    left: &Type<'a>,
    right: &Type<'a>,
    position: Position,
) -> Result<Type<'a>, TypeError> {
    if !types_equal(left, right) {
        return Err(TypeError::new(
            "Left and right hand operators need to have the same type".into(),
            position,
        ));
    }
    let requires_numeric = matches!(
        operator,
        "+" | "-" | "*" | "/" | "%" | "<" | ">" | "<=" | ">="
    );
    let requires_boolean = matches!(operator, "&&" | "||");
    let requires_comparable = matches!(operator, "==" | "!=");
    if requires_numeric && !matches!(left, Type::Int | Type::Float) {
        return Err(TypeError::new(
            "Left and right hand operators need to be int or float".into(),
            position,
        ));
    } else if requires_boolean && !matches!(left, Type::Bool) {
        return Err(TypeError::new(
            "Left and right hand operators need to be bool".into(),
            position,
        ));
    } else if requires_comparable && !matches!(left, Type::Int | Type::Float | Type::Bool) {
        return Err(TypeError::new(
            "Left and right hand operators need to be int, float or bool".into(),
            position,
        ));
    }
    let returns_bool = matches!(
        operator,
        "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||"
    );
    Ok(if returns_bool {
        Type::Bool
    } else {
        left.clone()
    })
}

// Loop bounds use the enclosing scope; only the body can see the new indices.
fn typecheck_loop<'a>(
    range: Vec<(&'a str, parsed::Expression<'a>)>,
    body: parsed::Expression<'a>,
    environment: &mut TypeEnvironment<'a>,
) -> Result<(LoopRange<'a>, Expression<'a>), TypeError> {
    let range = range
        .into_iter()
        .map(|(variable, bound)| {
            let bound = typecheck_expression(bound, environment)?;
            if !matches!(bound.resolved_type, Type::Int) {
                return Err(TypeError::new(
                    "Cannot iterate to non-integer value".into(),
                    bound.position,
                ));
            }
            Ok((variable, bound))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let body = environment.with_scope(|environment| {
        for (variable, bound) in &range {
            environment.add_identifier(variable, Type::Int, bound.position)?;
        }
        typecheck_expression(body, environment)
    })?;
    Ok((range, body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lexer, parser};

    fn parse(source: &str) -> Vec<parsed::Command<'_>> {
        let tokens = lexer::lex(source).unwrap_or_else(|err| panic!("{err}"));
        parser::parse(tokens).unwrap_or_else(|err| panic!("{err}"))
    }

    fn check(source: &str) -> Vec<Command<'_>> {
        typecheck(parse(source)).unwrap_or_else(|err| panic!("{err}"))
    }

    #[test]
    fn lowering_preserves_syntax_and_annotates_nested_expressions() {
        let parsed = parse("show 1 + 2\n");
        assert_eq!(
            parsed[0].to_string(),
            "(ShowCmd (BinopExpr (IntExpr 1) + (IntExpr 2)))"
        );
        let typed = typecheck(parsed).unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            typed[0].to_string(),
            "(ShowCmd (BinopExpr (IntType) (IntExpr (IntType) 1) + (IntExpr (IntType) 2)))"
        );
    }

    #[test]
    fn named_types_are_resolved_through_declarations_arrays_and_field_access() {
        let commands = check("struct Point {\nx : int\n}\nstruct Shape {\npoints : Point[]\n}\nfn first(s : Shape) : Point {\nreturn s.points[0]\n}\nshow first(Shape { [Point { 7 }] }).x\n");
        let CommandType::Function {
            parameters,
            return_type,
            statements,
            ..
        } = commands[2].node.as_ref()
        else {
            panic!("expected function");
        };
        let point = Type::Struct {
            name: "Point",
            elements: vec![("x", Type::Int)],
        };
        let points = Type::Array {
            element_type: Box::new(point.clone()),
            rank: 1,
        };
        let shape = Type::Struct {
            name: "Shape",
            elements: vec![("points", points)],
        };
        assert_eq!(parameters[0].1, shape);
        assert_eq!(*return_type, point);
        let StatementType::Return { value } = &statements[0].node else {
            panic!("expected return");
        };
        assert_eq!(value.resolved_type, point);
        let CommandType::Show { expression } = commands[3].node.as_ref() else {
            panic!("expected show");
        };
        assert_eq!(expression.resolved_type, Type::Int);
    }

    #[test]
    fn typed_functions_record_explicit_and_implicit_returns() {
        let commands = check("fn empty() : void {\n}\nfn explicit() : void {\nreturn void\n}\nfn recursive(n : int) : int {\nreturn if n == 0 then n else recursive(n - 1)\n}\n");
        let returns: Vec<_> = commands
            .iter()
            .map(|command| {
                let CommandType::Function { has_return, .. } = command.node.as_ref() else {
                    panic!("expected function");
                };
                *has_return
            })
            .collect();
        assert_eq!(returns, [false, true, true]);
        assert!(typecheck(parse("fn missing() : int {\n}\n")).is_err());
        assert!(typecheck(parse("fn wrong() : int {\nreturn true\n}\n")).is_err());
    }
}
