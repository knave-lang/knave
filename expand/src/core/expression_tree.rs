use super::expression_operators::{BinaryOperator, UnaryOperator};
use super::template_tokens::Unsupported;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateLiteral<'t> {
    Number(&'t str),
    Text,
    Character,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplateExpression<'t> {
    Placeholder(usize),
    Literal(TemplateLiteral<'t>),
    Path(Vec<&'t str>),
    Reference { mutable: bool, value: Box<Self> },
    Unary(UnaryOperator, Box<Self>),
    Binary(BinaryOperator, Box<Self>, Box<Self>),
    Cast(Box<Self>, Option<&'t str>),
    Call(Box<Self>, Vec<Self>),
    MethodCall(Box<Self>, Vec<Self>),
    Field(Box<Self>),
    Index(Box<Self>, Box<Self>),
    Macro(Vec<&'t str>, Result<Vec<Self>, Unsupported>),
    Block(Vec<Self>),
    Closure(Vec<&'t str>, Box<Self>),
    Group(Box<Self>),
    Tuple(Vec<Self>),
    Array(Vec<Self>),
    Assignment(Option<BinaryOperator>, Box<Self>, Box<Self>),
    Let(Option<&'t str>, Box<Self>),
    If(Box<Self>, Box<Self>, Option<Box<Self>>),
    Match(Box<Self>, Vec<TemplateArm<'t>>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateArm<'t> {
    pub name: Option<&'t str>,
    pub guard: Option<TemplateExpression<'t>>,
    pub body: TemplateExpression<'t>,
}
