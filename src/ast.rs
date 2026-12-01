//! Parsed syntax, before name resolution and typechecking.

use crate::utils::Position;
use std::fmt::{self, Display};

// -------------------------------------------------------------------------------------------- Command Nodes -----------------------------------------------------------------------------------------------

pub struct Command<'a> {
    pub position: Position,
    pub node: Box<CommandType<'a>>,
}

pub enum CommandType<'a> {
    Read {
        source: &'a str,
        destination: LValue<'a>,
    },
    Write {
        source: Expression<'a>,
        destination: &'a str,
    },
    Let {
        variable: LValue<'a>,
        rvalue: Expression<'a>,
    },
    Assert {
        condition: Expression<'a>,
        message: &'a str,
    },
    Print {
        message: &'a str,
    },
    Show {
        expression: Expression<'a>,
    },
    Time {
        command: Command<'a>,
    },
    Function {
        name: &'a str,
        parameters: Vec<(LValue<'a>, TypeSyntax<'a>)>,
        return_type: TypeSyntax<'a>,
        statements: Vec<Statement<'a>>,
    },
    Struct {
        name: &'a str,
        elements: Vec<(&'a str, TypeSyntax<'a>)>,
    },
}

impl Display for Command<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.node.as_ref() {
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
pub struct Expression<'a> {
    pub position: Position,
    pub node: Box<ExpressionType<'a>>,
}

#[derive(Debug)]
pub enum ExpressionType<'a> {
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
        name: &'a str,
    },
    ArrayLiteral {
        elements: Vec<Expression<'a>>,
    },
    ArrayIndex {
        array: Expression<'a>,
        indices: Vec<Expression<'a>>,
    },
    Dot {
        struct_variable: Expression<'a>,
        field: &'a str,
    },
    Call {
        function: &'a str,
        arguments: Vec<Expression<'a>>,
    },
    StructLiteral {
        name: &'a str,
        fields: Vec<Expression<'a>>,
    },
    Unop {
        operator: &'a str,
        expression: Expression<'a>,
    },
    Binop {
        operator: &'a str,
        left: Expression<'a>,
        right: Expression<'a>,
    },
    If {
        condition: Expression<'a>,
        then_branch: Expression<'a>,
        else_branch: Expression<'a>,
    },
    ArrayLoop {
        range: Vec<(&'a str, Expression<'a>)>,
        body: Expression<'a>,
    },
    SumLoop {
        range: Vec<(&'a str, Expression<'a>)>,
        body: Expression<'a>,
    },
}

impl Display for Expression<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.node.as_ref() {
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

pub struct Statement<'a> {
    pub node: StatementType<'a>,
}

pub enum StatementType<'a> {
    Let {
        variable: LValue<'a>,
        rvalue: Expression<'a>,
    },
    Assert {
        condition: Expression<'a>,
        message: &'a str,
    },
    Return {
        value: Expression<'a>,
    },
}

impl Display for Statement<'_> {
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
pub enum TypeSyntax<'a> {
    Int,
    Float,
    Bool,
    Void,
    Struct {
        name: &'a str,
    },
    Array {
        element_type: Box<TypeSyntax<'a>>,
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

pub struct LValue<'a> {
    pub position: Position,
    pub name: &'a str,
    pub node: LValueType<'a>,
}

pub enum LValueType<'a> {
    Variable,
    Array { indices: Vec<&'a str> },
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
