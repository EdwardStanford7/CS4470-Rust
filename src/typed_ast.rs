//! AST produced by typechecking and consumed by assembly generation.

pub use crate::ast::{LValue, LValueType};
use crate::utils::Position;
use std::fmt::{self, Display};

/// Owns AST nodes in chunks. Dropping it also drops each node's owned vectors and types.
/// Source text (`'src`) and node storage (`'ast`) have independent lifetimes.
#[derive(Default)]
pub struct AstArena<'src, 'ast> {
    pub commands: typed_arena::Arena<Command<'src, 'ast>>,
    pub expressions: typed_arena::Arena<Expression<'src, 'ast>>,
}

impl<'src, 'ast> AstArena<'src, 'ast> {
    pub fn with_capacity(commands: usize, expressions: usize) -> Self {
        Self {
            commands: typed_arena::Arena::with_capacity(commands),
            expressions: typed_arena::Arena::with_capacity(expressions),
        }
    }
}

// -------------------------------------------------------------------------------------------- Command Nodes -----------------------------------------------------------------------------------------------

pub struct Command<'src, 'ast> {
    pub node: CommandType<'src, 'ast>,
}

pub enum CommandType<'src, 'ast> {
    Read {
        source: &'src str,
        destination: LValue<'src>,
    },
    Write {
        source: &'ast Expression<'src, 'ast>,
        destination: &'src str,
    },
    Let {
        variable: LValue<'src>,
        rvalue: &'ast Expression<'src, 'ast>,
    },
    Assert {
        condition: &'ast Expression<'src, 'ast>,
        message: &'src str,
    },
    Print {
        message: &'src str,
    },
    Show {
        expression: &'ast Expression<'src, 'ast>,
    },
    Time {
        command: &'ast Command<'src, 'ast>,
    },
    Function {
        name: &'src str,
        parameters: Vec<(LValue<'src>, Type<'src>)>,
        return_type: Type<'src>,
        statements: Vec<Statement<'src, 'ast>>,
        has_return: bool,
    },
    Struct {
        name: &'src str,
        elements: Vec<(&'src str, Type<'src>)>,
    },
}

impl Display for Command<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.node {
            CommandType::Read {
                source,
                destination,
            } => {
                write!(f, "(ReadCmd \"{}\" {})", source, destination)
            }
            CommandType::Write {
                source,
                destination,
            } => {
                write!(f, "(WriteCmd {} \"{}\")", source, destination)
            }
            CommandType::Let { variable, rvalue } => {
                write!(f, "(LetCmd {} {})", variable, rvalue)
            }
            CommandType::Assert { condition, message } => {
                write!(f, "(AssertCmd {} \"{}\")", condition, message)
            }
            CommandType::Print { message } => {
                write!(f, "(PrintCmd \"{}\")", message)
            }
            CommandType::Show { expression } => {
                write!(f, "(ShowCmd {})", expression)
            }
            CommandType::Time { command } => {
                write!(f, "(TimeCmd {})", command)
            }
            CommandType::Function {
                name,
                parameters,
                return_type,
                statements,
                has_return: _,
            } => {
                write!(f, "(FnCmd {} ((", name)?;
                let mut first = true;
                for (var, typ) in parameters {
                    if !first {
                        write!(f, " ")?;
                    }
                    write!(f, "{}", var)?;
                    write_type_suffix(f, typ)?;
                    first = false;
                }
                write!(f, "))")?;
                write_type_suffix(f, return_type)?;
                for stmt in statements {
                    write!(f, " {}", stmt)?;
                }
                write!(f, ")")
            }
            CommandType::Struct { name, elements } => {
                write!(f, "(StructCmd {}", name)?;
                for (field, typ) in elements {
                    write!(f, " {}", field)?;
                    write_type_suffix(f, typ)?;
                }
                write!(f, ")")
            }
        }
    }
}

// -------------------------------------------------------------------------------------------- Expression Nodes -----------------------------------------------------------------------------------------------

#[derive(Debug)]
pub struct Expression<'src, 'ast> {
    pub position: Position,
    pub node: ExpressionType<'src, 'ast>,
    pub resolved_type: Type<'src>,
}

pub type LoopRange<'src, 'ast> = Vec<(&'src str, &'ast Expression<'src, 'ast>)>;

#[derive(Debug)]
pub enum ExpressionType<'src, 'ast> {
    Int {
        value: i64,
    },
    Float {
        value: f64,
    },
    True,
    False,
    Void,
    Variable {
        name: &'src str,
    },
    ArrayLiteral {
        elements: Vec<&'ast Expression<'src, 'ast>>,
    },
    ArrayIndex {
        array: &'ast Expression<'src, 'ast>,
        indices: Vec<&'ast Expression<'src, 'ast>>,
    },
    Dot {
        struct_variable: &'ast Expression<'src, 'ast>,
        field: &'src str,
    },
    Call {
        function: &'src str,
        arguments: Vec<&'ast Expression<'src, 'ast>>,
    },
    StructLiteral {
        name: &'src str,
        fields: Vec<&'ast Expression<'src, 'ast>>,
    },
    Unop {
        operator: &'src str,
        expression: &'ast Expression<'src, 'ast>,
    },
    Binop {
        operator: &'src str,
        left: &'ast Expression<'src, 'ast>,
        right: &'ast Expression<'src, 'ast>,
    },
    If {
        condition: &'ast Expression<'src, 'ast>,
        then_branch: &'ast Expression<'src, 'ast>,
        else_branch: &'ast Expression<'src, 'ast>,
    },
    ArrayLoop {
        range: LoopRange<'src, 'ast>,
        body: &'ast Expression<'src, 'ast>,
    },
    SumLoop {
        range: LoopRange<'src, 'ast>,
        body: &'ast Expression<'src, 'ast>,
    },
}

impl Display for Expression<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.node {
            ExpressionType::Int { value } => {
                write!(f, "(IntExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                write!(f, " {})", value)
            }
            ExpressionType::Float { value } => {
                write!(f, "(FloatExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                write!(f, " {})", *value as i64)
            }
            ExpressionType::True => {
                write!(f, "(TrueExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                write!(f, ")")
            }
            ExpressionType::False => {
                write!(f, "(FalseExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                write!(f, ")")
            }
            ExpressionType::Void => {
                write!(f, "(VoidExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                write!(f, ")")
            }
            ExpressionType::Variable { name } => {
                write!(f, "(VarExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                write!(f, " {})", name)
            }
            ExpressionType::ArrayLiteral { elements } => {
                write!(f, "(ArrayLiteralExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                for element in elements {
                    write!(f, " {}", element)?;
                }
                write!(f, ")")
            }
            ExpressionType::ArrayIndex { array, indices } => {
                write!(f, "(ArrayIndexExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                write!(f, " {}", array)?;
                for index in indices {
                    write!(f, " {}", index)?;
                }
                write!(f, ")")
            }
            ExpressionType::Dot {
                struct_variable,
                field,
            } => {
                write!(f, "(DotExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                write!(f, " {} {})", struct_variable, field)
            }
            ExpressionType::Call {
                function,
                arguments,
            } => {
                write!(f, "(CallExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                write!(f, " {}", function)?;
                for arg in arguments {
                    write!(f, " {}", arg)?;
                }
                write!(f, ")")
            }
            ExpressionType::StructLiteral { name, fields } => {
                write!(f, "(StructLiteralExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                write!(f, " {}", name)?;
                for field in fields {
                    write!(f, " {}", field)?;
                }
                write!(f, ")")
            }
            ExpressionType::Unop {
                operator,
                expression,
            } => {
                write!(f, "(UnopExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                write!(f, " {} {})", operator, expression)
            }
            ExpressionType::Binop {
                operator,
                left,
                right,
            } => {
                write!(f, "(BinopExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                write!(f, " {} {} {})", left, operator, right)
            }
            ExpressionType::If {
                condition,
                then_branch,
                else_branch,
            } => {
                write!(f, "(IfExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                write!(f, " {} {} {})", condition, then_branch, else_branch)
            }
            ExpressionType::ArrayLoop { range, body } => {
                write!(f, "(ArrayLoopExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                for (var, expr) in range {
                    write!(f, " {} {}", var, expr)?;
                }
                write!(f, " {})", body)
            }
            ExpressionType::SumLoop { range, body } => {
                write!(f, "(SumLoopExpr")?;
                write_type_suffix(f, &self.resolved_type)?;
                for (var, expr) in range {
                    write!(f, " {} {}", var, expr)?;
                }
                write!(f, " {})", body)
            }
        }
    }
}

// -------------------------------------------------------------------------------------------- Statement Nodes -----------------------------------------------------------------------------------------------

pub struct Statement<'src, 'ast> {
    pub node: StatementType<'src, 'ast>,
}

pub enum StatementType<'src, 'ast> {
    Let {
        variable: LValue<'src>,
        rvalue: &'ast Expression<'src, 'ast>,
    },
    Assert {
        condition: &'ast Expression<'src, 'ast>,
        message: &'src str,
    },
    Return {
        value: &'ast Expression<'src, 'ast>,
    },
}

impl Display for Statement<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.node {
            StatementType::Let { variable, rvalue } => {
                write!(f, "(LetStmt {} {})", variable, rvalue)
            }
            StatementType::Assert { condition, message } => {
                write!(f, "(AssertStmt {} \"{}\")", condition, message)
            }
            StatementType::Return { value } => {
                write!(f, "(ReturnStmt {})", value)
            }
        }
    }
}

// -------------------------------------------------------------------------------------------- Type Nodes -----------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type<'src> {
    Int,
    Float,
    Bool,
    Void,
    Struct {
        name: &'src str,
        elements: Vec<(&'src str, Type<'src>)>,
    },
    Array {
        element_type: Box<Type<'src>>,
        rank: usize,
    },
    Function {
        param_types: Vec<Type<'src>>,
        return_type: Box<Type<'src>>,
    },
}

impl Type<'_> {
    pub fn isize(&self) -> isize {
        match self {
            Type::Int => 8,
            Type::Float => 8,
            Type::Bool => 8,
            Type::Void => 8,
            Type::Struct { name: _, elements } => {
                let mut size = 0;
                for (_, typ) in elements {
                    size += typ.isize();
                }
                size
            }
            Type::Array {
                element_type: _,
                rank,
            } => 8 + 8 * *rank as isize,
            Type::Function { .. } => unreachable!(),
        }
    }

    pub fn usize(&self) -> usize {
        match self {
            Type::Int => 8,
            Type::Float => 8,
            Type::Bool => 8,
            Type::Void => 8,
            Type::Struct { name: _, elements } => {
                let mut size = 0;
                for (_, typ) in elements {
                    size += typ.usize();
                }
                size
            }
            Type::Array {
                element_type: _,
                rank,
            } => 8 + 8 * *rank,
            Type::Function { .. } => unreachable!(),
        }
    }
}

fn write_type_suffix(f: &mut fmt::Formatter<'_>, typ: &Type<'_>) -> fmt::Result {
    write!(f, " {}", typ)
}

impl Display for Type<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self {
            Type::Int => write!(f, "(IntType)"),
            Type::Float => write!(f, "(FloatType)"),
            Type::Bool => write!(f, "(BoolType)"),
            Type::Void => write!(f, "(VoidType)"),
            Type::Struct { name, elements: _ } => write!(f, "(StructType {})", name),
            Type::Array { element_type, rank } => {
                write!(f, "(ArrayType {} {})", element_type, rank)
            }
            Type::Function {
                param_types: _,
                return_type,
            } => write!(f, "{}", return_type),
        }
    }
}
