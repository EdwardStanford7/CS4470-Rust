//! Parsed syntax, before name resolution and typechecking.

use crate::utils::Position;
use std::fmt::{self, Display};

/// Owns AST nodes in chunks. Dropping it also drops each node's owned vectors and types.
/// Source text (`'src`) and node storage (`'ast`) have independent lifetimes.
#[derive(Default)]
pub struct AstArena<'src, 'ast> {
    pub commands: typed_arena::Arena<Command<'src, 'ast>>,
    pub expressions: typed_arena::Arena<Expression<'src, 'ast>>,
}

// -------------------------------------------------------------------------------------------- Command Nodes -----------------------------------------------------------------------------------------------

pub struct Command<'src, 'ast> {
    pub position: Position,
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
        parameters: Vec<(LValue<'src>, TypeSyntax<'src>)>,
        return_type: TypeSyntax<'src>,
        statements: Vec<Statement<'src, 'ast>>,
    },
    Struct {
        name: &'src str,
        elements: Vec<(&'src str, TypeSyntax<'src>)>,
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
}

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
        range: Vec<(&'src str, &'ast Expression<'src, 'ast>)>,
        body: &'ast Expression<'src, 'ast>,
    },
    SumLoop {
        range: Vec<(&'src str, &'ast Expression<'src, 'ast>)>,
        body: &'ast Expression<'src, 'ast>,
    },
}

impl Display for Expression<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.node {
            ExpressionType::Int { value } => {
                write!(f, "(IntExpr")?;
                write!(f, " {})", value)
            }
            ExpressionType::Float { value } => {
                write!(f, "(FloatExpr")?;
                write!(f, " {})", *value as i64)
            }
            ExpressionType::True => {
                write!(f, "(TrueExpr")?;
                write!(f, ")")
            }
            ExpressionType::False => {
                write!(f, "(FalseExpr")?;
                write!(f, ")")
            }
            ExpressionType::Void => {
                write!(f, "(VoidExpr")?;
                write!(f, ")")
            }
            ExpressionType::Variable { name } => {
                write!(f, "(VarExpr")?;
                write!(f, " {})", name)
            }
            ExpressionType::ArrayLiteral { elements } => {
                write!(f, "(ArrayLiteralExpr")?;
                for element in elements {
                    write!(f, " {}", element)?;
                }
                write!(f, ")")
            }
            ExpressionType::ArrayIndex { array, indices } => {
                write!(f, "(ArrayIndexExpr")?;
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
                write!(f, " {} {})", struct_variable, field)
            }
            ExpressionType::Call {
                function,
                arguments,
            } => {
                write!(f, "(CallExpr")?;
                write!(f, " {}", function)?;
                for arg in arguments {
                    write!(f, " {}", arg)?;
                }
                write!(f, ")")
            }
            ExpressionType::StructLiteral { name, fields } => {
                write!(f, "(StructLiteralExpr")?;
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
                write!(f, " {} {})", operator, expression)
            }
            ExpressionType::Binop {
                operator,
                left,
                right,
            } => {
                write!(f, "(BinopExpr")?;
                write!(f, " {} {} {})", left, operator, right)
            }
            ExpressionType::If {
                condition,
                then_branch,
                else_branch,
            } => {
                write!(f, "(IfExpr")?;
                write!(f, " {} {} {})", condition, then_branch, else_branch)
            }
            ExpressionType::ArrayLoop { range, body } => {
                write!(f, "(ArrayLoopExpr")?;
                for (var, expr) in range {
                    write!(f, " {} {}", var, expr)?;
                }
                write!(f, " {})", body)
            }
            ExpressionType::SumLoop { range, body } => {
                write!(f, "(SumLoopExpr")?;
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

/// A type annotation as written in the source; named types are resolved later.
#[derive(Debug)]
pub enum TypeSyntax<'src> {
    Int,
    Float,
    Bool,
    Void,
    Struct {
        name: &'src str,
    },
    Array {
        element_type: Box<TypeSyntax<'src>>,
        rank: usize,
    },
}

fn write_type_suffix(f: &mut fmt::Formatter<'_>, typ: &TypeSyntax<'_>) -> fmt::Result {
    write!(f, " {}", typ)
}

impl Display for TypeSyntax<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int => write!(f, "(IntType)"),
            Self::Float => write!(f, "(FloatType)"),
            Self::Bool => write!(f, "(BoolType)"),
            Self::Void => write!(f, "(VoidType)"),
            Self::Struct { name } => write!(f, "(StructType {})", name),
            Self::Array { element_type, rank } => {
                write!(f, "(ArrayType {} {})", element_type, rank)
            }
        }
    }
}

// -------------------------------------------------------------------------------------------- LValue Nodes -----------------------------------------------------------------------------------------------

#[derive(Clone)]
pub struct LValue<'src> {
    pub position: Position,
    pub name: &'src str,
    pub node: LValueType<'src>,
}

#[derive(Clone)]
pub enum LValueType<'src> {
    Variable,
    Array { indices: Vec<&'src str> },
}

impl Display for LValue<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.node {
            LValueType::Variable => write!(f, "(VarLValue {})", self.name),
            LValueType::Array { indices } => {
                write!(f, "(ArrayLValue {}", self.name)?;
                for idx in indices {
                    write!(f, " {}", idx)?;
                }
                write!(f, ")")
            }
        }
    }
}
