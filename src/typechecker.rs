use crate::ast::{self as parsed, TypeSyntax};
use crate::typed_ast::*;
use crate::utils::*;

/// Read parsed syntax and allocate an independent, fully resolved typed tree.
pub fn typecheck<'src, 'ast>(
    commands: &[&parsed::Command<'src, '_>],
    arena: &'ast AstArena<'src, 'ast>,
) -> Result<Vec<&'ast Command<'src, 'ast>>, TypeError> {
    let mut environment = TypeEnvironment::new();
    populate_built_ins(&mut environment);
    commands
        .iter()
        .map(|command| typecheck_command(command, &mut environment, arena))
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

fn bind_lvalue<'src>(
    lvalue: &LValue<'src>,
    typ: Type<'src>,
    environment: &mut TypeEnvironment<'src>,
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

fn resolve_type<'src>(
    typ: &TypeSyntax<'src>,
    environment: &TypeEnvironment<'src>,
    position: Position,
) -> Result<Type<'src>, TypeError> {
    Ok(match typ {
        TypeSyntax::Int => Type::Int,
        TypeSyntax::Float => Type::Float,
        TypeSyntax::Bool => Type::Bool,
        TypeSyntax::Void => Type::Void,
        TypeSyntax::Struct { name } => environment.get_identifier(position, name)?,
        TypeSyntax::Array { element_type, rank } => Type::Array {
            element_type: Box::new(resolve_type(element_type, environment, position)?),
            rank: *rank,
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

fn typecheck_command<'src, 'ast>(
    command: &parsed::Command<'src, '_>,
    environment: &mut TypeEnvironment<'src>,
    arena: &'ast AstArena<'src, 'ast>,
) -> Result<&'ast Command<'src, 'ast>, TypeError> {
    use parsed::CommandType as Parsed;
    let position = command.position;
    let node = match &command.node {
        Parsed::Read {
            source,
            destination,
        } => {
            let rgba = environment.get_identifier(position, "rgba")?;
            let image_type = Type::Array {
                element_type: Box::new(rgba),
                rank: 2,
            };
            bind_lvalue(destination, image_type, environment)?;
            CommandType::Read {
                source,
                destination: destination.clone(),
            }
        }
        Parsed::Write {
            source,
            destination,
        } => {
            let source = typecheck_expression(source, environment, arena)?;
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
            let rvalue = typecheck_expression(rvalue, environment, arena)?;
            bind_lvalue(variable, rvalue.resolved_type.clone(), environment)?;
            CommandType::Let {
                variable: variable.clone(),
                rvalue,
            }
        }
        Parsed::Assert { condition, message } => {
            let condition = typecheck_condition(condition, environment, arena)?;
            CommandType::Assert { condition, message }
        }
        Parsed::Print { message } => CommandType::Print { message },
        Parsed::Show { expression } => CommandType::Show {
            expression: typecheck_expression(expression, environment, arena)?,
        },
        Parsed::Time { command } => CommandType::Time {
            command: typecheck_command(command, environment, arena)?,
        },
        Parsed::Struct { name, elements } => {
            let mut resolved_elements = Vec::with_capacity(elements.len());
            for (element_name, element_type) in elements {
                if resolved_elements
                    .iter()
                    .any(|(name, _)| *name == *element_name)
                {
                    return Err(TypeError::new(
                        format!("Duplicate field name {} in struct", element_name),
                        position,
                    ));
                }
                let element_type = resolve_type(element_type, environment, position)?;
                resolved_elements.push((*element_name, element_type));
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
                .iter()
                .map(|(param, typ)| {
                    let typ = resolve_type(typ, environment, param.position)?;
                    Ok((param.clone(), typ))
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
                    .iter()
                    .map(|statement| {
                        typecheck_statement(statement, &return_type, environment, arena)
                    })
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
    Ok(arena.commands.alloc(Command { node }))
}

fn typecheck_statement<'src, 'ast>(
    statement: &parsed::Statement<'src, '_>,
    return_type: &Type<'src>,
    environment: &mut TypeEnvironment<'src>,
    arena: &'ast AstArena<'src, 'ast>,
) -> Result<Statement<'src, 'ast>, TypeError> {
    use parsed::StatementType as Parsed;
    let node = match &statement.node {
        Parsed::Let { variable, rvalue } => {
            let rvalue = typecheck_expression(rvalue, environment, arena)?;
            bind_lvalue(variable, rvalue.resolved_type.clone(), environment)?;
            StatementType::Let {
                variable: variable.clone(),
                rvalue,
            }
        }
        Parsed::Assert { condition, message } => {
            let condition = typecheck_condition(condition, environment, arena)?;
            StatementType::Assert { condition, message }
        }
        Parsed::Return { value } => {
            let value = typecheck_expression(value, environment, arena)?;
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

fn typecheck_condition<'src, 'ast>(
    condition: &parsed::Expression<'src, '_>,
    environment: &mut TypeEnvironment<'src>,
    arena: &'ast AstArena<'src, 'ast>,
) -> Result<&'ast Expression<'src, 'ast>, TypeError> {
    let condition = typecheck_expression(condition, environment, arena)?;
    if !matches!(condition.resolved_type, Type::Bool) {
        return Err(TypeError::new(
            "Asserted expression must be boolean".into(),
            condition.position,
        ));
    }
    Ok(condition)
}

fn typecheck_expression<'src, 'ast>(
    expression: &parsed::Expression<'src, '_>,
    environment: &mut TypeEnvironment<'src>,
    arena: &'ast AstArena<'src, 'ast>,
) -> Result<&'ast Expression<'src, 'ast>, TypeError> {
    use parsed::ExpressionType as Parsed;
    let position = expression.position;
    let (node, resolved_type) = match &expression.node {
        Parsed::Int { value } => (ExpressionType::Int { value: *value }, Type::Int),
        Parsed::Float { value } => (ExpressionType::Float { value: *value }, Type::Float),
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
            let mut elements = elements.iter();
            let first = elements
                .next()
                .ok_or_else(|| TypeError::new("Array literal cannot be empty".into(), position))?;
            let first = typecheck_expression(first, environment, arena)?;
            let element_type = first.resolved_type.clone();
            let mut typed_elements = vec![first];
            for (i, element) in elements.enumerate() {
                let element = typecheck_expression(element, environment, arena)?;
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
            let array = typecheck_expression(array, environment, arena)?;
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
                .iter()
                .map(|index| {
                    let index = typecheck_expression(index, environment, arena)?;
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
            let struct_variable = typecheck_expression(struct_variable, environment, arena)?;
            let Type::Struct { elements, .. } = &struct_variable.resolved_type else {
                return Err(TypeError::new(
                    "Expression is not a struct and cannot be indexed into".into(),
                    position,
                ));
            };
            let field_type = elements
                .iter()
                .find(|(name, _)| *name == *field)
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
                .iter()
                .zip(&param_types)
                .enumerate()
                .map(|(i, (argument, param_type))| {
                    let argument = typecheck_expression(argument, environment, arena)?;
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
                .iter()
                .zip(elements)
                .map(|(field, (field_name, field_type))| {
                    let field = typecheck_expression(field, environment, arena)?;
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
            let expression = typecheck_expression(expression, environment, arena)?;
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
            let left = typecheck_expression(left, environment, arena)?;
            let right = typecheck_expression(right, environment, arena)?;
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
            let condition = typecheck_expression(condition, environment, arena)?;
            if !matches!(condition.resolved_type, Type::Bool) {
                return Err(TypeError::new(
                    "Type of condition for if expression must be boolean".into(),
                    position,
                ));
            }
            let then_branch = typecheck_expression(then_branch, environment, arena)?;
            let else_branch = typecheck_expression(else_branch, environment, arena)?;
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
            let (range, body) = typecheck_loop(range, body, environment, arena)?;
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
            let (range, body) = typecheck_loop(range, body, environment, arena)?;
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
    Ok(arena.expressions.alloc(Expression {
        position,
        node,
        resolved_type,
    }))
}

fn typecheck_binop<'src>(
    operator: &str,
    left: &Type<'src>,
    right: &Type<'src>,
    position: Position,
) -> Result<Type<'src>, TypeError> {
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
fn typecheck_loop<'src, 'ast>(
    range: &[(&'src str, &parsed::Expression<'src, '_>)],
    body: &parsed::Expression<'src, '_>,
    environment: &mut TypeEnvironment<'src>,
    arena: &'ast AstArena<'src, 'ast>,
) -> Result<(LoopRange<'src, 'ast>, &'ast Expression<'src, 'ast>), TypeError> {
    let range = range
        .iter()
        .map(|(variable, bound)| {
            let bound = typecheck_expression(bound, environment, arena)?;
            if !matches!(bound.resolved_type, Type::Int) {
                return Err(TypeError::new(
                    "Cannot iterate to non-integer value".into(),
                    bound.position,
                ));
            }
            Ok((*variable, bound))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let body = environment.with_scope(|environment| {
        for (variable, bound) in &range {
            environment.add_identifier(variable, Type::Int, bound.position)?;
        }
        typecheck_expression(body, environment, arena)
    })?;
    Ok((range, body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lexer, parser};

    fn parse<'src, 'ast>(
        source: &'src str,
        arena: &'ast parsed::AstArena<'src, 'ast>,
    ) -> Vec<&'ast parsed::Command<'src, 'ast>> {
        let tokens = lexer::lex(source).unwrap_or_else(|err| panic!("{err}"));
        parser::parse(tokens, arena).unwrap_or_else(|err| panic!("{err}"))
    }

    // Returning typed nodes after the parsed arena is dropped also checks that
    // lowering does not accidentally retain references into parsed storage.
    fn check<'src, 'ast>(
        source: &'src str,
        arena: &'ast AstArena<'src, 'ast>,
    ) -> Vec<&'ast Command<'src, 'ast>> {
        let parsed_arena = parsed::AstArena::default();
        let parsed = parse(source, &parsed_arena);
        typecheck(&parsed, arena).unwrap_or_else(|err| panic!("{err}"))
    }

    #[test]
    fn lowering_preserves_syntax_and_annotates_nested_expressions() {
        let parsed_arena = parsed::AstArena::default();
        let typed_arena = AstArena::default();
        let parsed = parse("show 1 + 2\n", &parsed_arena);
        assert_eq!(
            parsed[0].to_string(),
            "(ShowCmd (BinopExpr (IntExpr 1) + (IntExpr 2)))"
        );
        let typed = typecheck(&parsed, &typed_arena).unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            typed[0].to_string(),
            "(ShowCmd (BinopExpr (IntType) (IntExpr (IntType) 1) + (IntExpr (IntType) 2)))"
        );
    }

    #[test]
    fn named_types_are_resolved_through_declarations_arrays_and_field_access() {
        let arena = AstArena::default();
        let commands = check("struct Point {\nx : int\n}\nstruct Shape {\npoints : Point[]\n}\nfn first(s : Shape) : Point {\nreturn s.points[0]\n}\nshow first(Shape { [Point { 7 }] }).x\n", &arena);
        let CommandType::Function {
            parameters,
            return_type,
            statements,
            ..
        } = &commands[2].node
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
        let CommandType::Show { expression } = &commands[3].node else {
            panic!("expected show");
        };
        assert_eq!(expression.resolved_type, Type::Int);
    }

    #[test]
    fn typed_functions_record_explicit_and_implicit_returns() {
        let arena = AstArena::default();
        let commands = check("fn empty() : void {\n}\nfn explicit() : void {\nreturn void\n}\nfn recursive(n : int) : int {\nreturn if n == 0 then n else recursive(n - 1)\n}\n", &arena);
        let returns: Vec<_> = commands
            .iter()
            .map(|command| {
                let CommandType::Function { has_return, .. } = &command.node else {
                    panic!("expected function");
                };
                *has_return
            })
            .collect();
        assert_eq!(returns, [false, true, true]);
        let parsed_arena = parsed::AstArena::default();
        assert!(typecheck(&parse("fn missing() : int {\n}\n", &parsed_arena), &arena).is_err());
        assert!(typecheck(
            &parse("fn wrong() : int {\nreturn true\n}\n", &parsed_arena),
            &arena
        )
        .is_err());
    }

    #[test]
    fn nodes_survive_arena_growth_and_parsed_storage_release() {
        let source = "show [1, 2]\n".repeat(2_000);
        let arena = AstArena::default();
        let commands = check(&source, &arena);
        assert_eq!(commands.len(), 2_000);
        assert_eq!(arena.commands.len(), 2_000);
        assert_eq!(arena.expressions.len(), 6_000);
        let expected = "(ShowCmd (ArrayLiteralExpr (ArrayType (IntType) 1) (IntExpr (IntType) 1) (IntExpr (IntType) 2)))";
        assert_eq!(commands[0].to_string(), expected);
        assert_eq!(commands[1_999].to_string(), expected);
    }
}
