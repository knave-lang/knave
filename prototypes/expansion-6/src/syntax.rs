#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    Number(i64),
    Symbol(String),
    List(Vec<Form>),
}

impl Form {
    pub fn symbol(name: &str) -> Self {
        Self::Symbol(name.to_string())
    }

    pub fn list(items: Vec<Form>) -> Self {
        Self::List(items)
    }

    pub fn items(&self) -> &[Form] {
        match self {
            Self::List(items) => items,
            Self::Number(_) | Self::Symbol(_) => &[],
        }
    }

    pub fn head(&self) -> Option<&str> {
        match self.items().first() {
            Some(Self::Symbol(name)) => Some(name),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic(pub String);

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Number(i64),
    Global(String),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Block(Vec<BodyItem>),
    Call(Box<Expr>, Vec<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum BodyItem {
    Let(String, Expr),
    Expr(Expr),
}

#[derive(Debug, Default, PartialEq)]
pub struct Program {
    pub definitions: Vec<(String, Expr)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KernelForm {
    Expression(ExpressionForm),
    Definition(DefinitionForm),
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExpressionForm {
    If,
    Do,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DefinitionForm {
    Def,
    Use,
}

impl KernelForm {
    pub fn of(form: &Form) -> Option<Self> {
        Self::named(form.head()?)
    }

    pub fn named(name: &str) -> Option<Self> {
        match name {
            "if" => Some(Self::Expression(ExpressionForm::If)),
            "do" => Some(Self::Expression(ExpressionForm::Do)),
            "def" => Some(Self::Definition(DefinitionForm::Def)),
            "use" => Some(Self::Definition(DefinitionForm::Use)),
            "local" => Some(Self::Local),
            _ => None,
        }
    }
}
