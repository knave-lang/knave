use std::rc::Rc;

use super::{
    BindingId, FieldLabel, LambdaOrigin, Literal, MapOperation, Pattern, ReferenceKind,
    RustTemplate, TypeExpr,
};
use crate::reader::Form;
use crate::scope::Scope;
use crate::source::Span;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Expr {
    kind: ExprKind,
    span: Span,
    #[serde(skip)]
    passing_expansion: Option<Scope>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum ExprKind {
    Leaf(Leaf),
    Fn(Rc<Lambda>),
    Call(Box<Expr>, Vec<Expr>),
    Recur(Vec<Expr>),
    Try(Box<Expr>),
    Infer(Box<Expr>),
    Borrow(ReferenceKind, Box<Expr>),
    Deref(Box<Expr>),
    Control(Control),
    Struct(StructExpr),
    Variant(BindingId, Vec<Expr>),
    LabeledVariant(BindingId, Vec<(FieldLabel, Expr)>),
    Assoc(KeyedPath),
    MapAt(MapOperation, Box<Expr>, Vec<Expr>),
    PushAt(Push),
    SetAt(KeyedPath),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Leaf {
    Literal(Literal),
    Var(BindingId),
    Quote(Form),
    Rust(Rc<RustTemplate>),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Control {
    Block(Block),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Match(Box<Expr>, Vec<Arm>),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Arm {
    pub pattern: Pattern,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct KeyedPath {
    pub value: Box<Expr>,
    pub steps: Vec<PathStep>,
    pub item: Box<Expr>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum PathStep {
    Field(FieldLabel),
    Key(Expr),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum StructExpr {
    New(BindingId, Vec<(FieldLabel, Expr)>),
    Update(Box<Expr>, Vec<(FieldLabel, Expr)>),
    Field(Box<Expr>, FieldLabel),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Binder {
    pub binding: BindingId,
    pub annotation: Option<TypeExpr>,
    pub span: Span,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Lambda {
    pub params: Vec<Binder>,
    pub body: Block,
    pub body_size: usize,
    pub origin: LambdaOrigin,
}

impl Lambda {
    pub fn annotations(&self) -> impl Iterator<Item = &TypeExpr> {
        self.params
            .iter()
            .filter_map(|param| param.annotation.as_ref())
            .chain(self.body.annotations())
    }

    pub fn new(params: Vec<Binder>, body: Block) -> Self {
        let body_size = body.expressions_run();
        Self {
            params,
            body,
            body_size,
            origin: LambdaOrigin::Written,
        }
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Block {
    pub items: Vec<BodyItem>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum BodyItem {
    Let(Binder, Expr),
    Expr(Expr),
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Self {
            kind,
            span,
            passing_expansion: None,
        }
    }

    pub fn passed_by(self, passing_expansion: Option<Scope>) -> Self {
        Self {
            passing_expansion,
            ..self
        }
    }

    pub fn passing_expansion(&self) -> Option<Scope> {
        self.passing_expansion
    }

    pub fn kind(&self) -> &ExprKind {
        &self.kind
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn children(&self) -> Vec<&Expr> {
        match &self.kind {
            ExprKind::Leaf(_) => Vec::new(),
            ExprKind::Fn(lambda) => lambda.body.expressions().collect(),
            ExprKind::Call(callee, arguments) => {
                std::iter::once(callee.as_ref()).chain(arguments).collect()
            }
            ExprKind::Control(control) => control.children(),
            other => other.nested_children(),
        }
    }
}

impl ExprKind {
    fn nested_children(&self) -> Vec<&Expr> {
        match self {
            ExprKind::Recur(arguments) => arguments.iter().collect(),
            ExprKind::Try(value)
            | ExprKind::Infer(value)
            | ExprKind::Borrow(_, value)
            | ExprKind::Deref(value) => {
                vec![value]
            }
            ExprKind::Struct(structure) => structure.children(),
            ExprKind::Variant(_, arguments) => arguments.iter().collect(),
            ExprKind::LabeledVariant(_, fields) => fields.iter().map(|(_, value)| value).collect(),
            other => other.collection_children(),
        }
    }

    fn collection_children(&self) -> Vec<&Expr> {
        match self {
            ExprKind::Assoc(path) | ExprKind::SetAt(path) => path.arguments(),
            ExprKind::MapAt(_, value, arguments) => {
                std::iter::once(value.as_ref()).chain(arguments).collect()
            }
            ExprKind::PushAt(push) => vec![push.target.as_ref(), push.item.as_ref()],
            _ => Vec::new(),
        }
    }
}

impl Control {
    fn children(&self) -> Vec<&Expr> {
        match self {
            Control::Block(block) => block.expressions().collect(),
            Control::If(test, then, otherwise) => vec![test, then, otherwise],
            Control::Match(value, arms) => std::iter::once(value.as_ref())
                .chain(arms.iter().flat_map(|arm| arm.body.expressions()))
                .collect(),
        }
    }
}

impl StructExpr {
    fn children(&self) -> Vec<&Expr> {
        match self {
            StructExpr::New(_, fields) => fields.iter().map(|(_, value)| value).collect(),
            StructExpr::Update(base, fields) => std::iter::once(base.as_ref())
                .chain(fields.iter().map(|(_, value)| value))
                .collect(),
            StructExpr::Field(value, _) => vec![value],
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Push {
    pub target: Box<Expr>,
    pub item: Box<Expr>,
}

impl Block {
    pub fn annotations(&self) -> impl Iterator<Item = &TypeExpr> {
        self.items.iter().filter_map(|item| match item {
            BodyItem::Let(binder, _) => binder.annotation.as_ref(),
            BodyItem::Expr(_) => None,
        })
    }

    pub fn expressions_run(&self) -> usize {
        let mut pending: Vec<&Expr> = self.expressions().collect();
        let mut count = 0;
        while let Some(expr) = pending.pop() {
            count += 1;
            match expr.kind() {
                ExprKind::Fn(_) => {}
                ExprKind::Leaf(_) => {}
                ExprKind::Call(callee, arguments) => {
                    pending.push(callee);
                    pending.extend(arguments);
                }
                ExprKind::Control(Control::If(test, then, otherwise)) => {
                    pending.extend([test.as_ref(), then.as_ref(), otherwise.as_ref()]);
                }
                ExprKind::Control(Control::Block(block)) => pending.extend(block.expressions()),
                _ => pending.extend(expr.children()),
            }
        }
        count.max(1)
    }

    pub fn expressions(&self) -> impl Iterator<Item = &Expr> {
        self.items.iter().map(BodyItem::expr)
    }
}

impl BodyItem {
    pub fn expr(&self) -> &Expr {
        match self {
            BodyItem::Let(_, value) | BodyItem::Expr(value) => value,
        }
    }
}

#[cfg(test)]
mod body_size_tests {
    use std::rc::Rc;

    use super::{Block, BodyItem, Control, Expr, ExprKind, Lambda, Leaf, Literal};
    use crate::source::{SourceId, Span};

    struct BodyFixture;

    impl BodyFixture {
        fn expr(kind: ExprKind) -> Expr {
            Expr::new(kind, Span::new(SourceId::new(0), 0..0))
        }

        fn leaf() -> Expr {
            Self::expr(ExprKind::Leaf(Leaf::Literal(Literal::Bool(true))))
        }

        fn block(exprs: Vec<Expr>) -> Block {
            Block {
                items: exprs.into_iter().map(BodyItem::Expr).collect(),
            }
        }

        fn function_of(exprs: Vec<Expr>) -> Expr {
            Self::expr(ExprKind::Fn(Rc::new(Lambda::new(
                Vec::new(),
                Self::block(exprs),
            ))))
        }
    }

    #[test]
    fn a_body_counts_each_expression_it_runs() {
        let call = BodyFixture::expr(ExprKind::Call(
            Box::new(BodyFixture::leaf()),
            vec![BodyFixture::leaf(), BodyFixture::leaf()],
        ));
        assert_eq!(BodyFixture::block(vec![call]).expressions_run(), 4);
    }

    #[test]
    fn a_body_counts_a_function_it_makes_but_not_that_function_body() {
        let function = BodyFixture::function_of(vec![BodyFixture::leaf(); 5]);
        assert_eq!(BodyFixture::block(vec![function]).expressions_run(), 1);
    }

    #[test]
    fn a_body_counts_both_branches_and_the_test_of_an_if() {
        let branch = BodyFixture::expr(ExprKind::Control(Control::If(
            Box::new(BodyFixture::leaf()),
            Box::new(BodyFixture::leaf()),
            Box::new(BodyFixture::leaf()),
        )));
        assert_eq!(BodyFixture::block(vec![branch]).expressions_run(), 4);
    }

    #[test]
    fn a_body_counts_the_expressions_of_a_nested_block() {
        let nested = BodyFixture::expr(ExprKind::Control(Control::Block(BodyFixture::block(
            vec![BodyFixture::leaf(); 3],
        ))));
        assert_eq!(BodyFixture::block(vec![nested]).expressions_run(), 4);
    }

    #[test]
    fn a_body_counts_the_value_of_a_borrow() {
        let borrow = BodyFixture::expr(ExprKind::Deref(Box::new(BodyFixture::leaf())));
        assert_eq!(BodyFixture::block(vec![borrow]).expressions_run(), 2);
    }

    #[test]
    fn an_empty_body_still_costs_one() {
        assert_eq!(BodyFixture::block(Vec::new()).expressions_run(), 1);
    }
}
