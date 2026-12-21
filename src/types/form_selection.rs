use super::checker::TypeChecker;
use super::collection_call_selection::CollectionCallSelection;
use super::expectation::Expectation;
use super::forms::{
    Application, Borrowing, ChildTyping, ClosureLiteral, Conditional, Dereference,
    ExpectedFunction, ExpressionForm, FieldAccess, IfOperands, InlineRust,
    LabeledVariantConstruction, LiteralValue, PatternMatch, Propagation, Recurrence, Sequence,
    ShallowResolution, StructConstruction, StructUpdate, TypeTextRequest, VariableReference,
    VariantConstruction,
};
use super::problems::{MismatchContext, TypeProblems};
use super::ty::Type;
use super::typed::TypedExpr;
use crate::core::{Control, Expr, ExprKind, Lambda, Leaf, StructExpr};
use crate::diagnostic::Diagnostic;

pub(super) struct FormSelection<'e> {
    expr: &'e Expr,
    expectation: Option<&'e Expectation<'e>>,
}

impl<'e> FormSelection<'e> {
    pub(super) fn of(expr: &'e Expr) -> Self {
        Self {
            expr,
            expectation: None,
        }
    }

    pub(super) fn of_expected(expr: &'e Expr, expectation: &'e Expectation<'e>) -> Self {
        Self {
            expr,
            expectation: Some(expectation),
        }
    }

    pub(super) fn type_in(&self, checker: &mut TypeChecker) -> Result<TypedExpr, Diagnostic> {
        match self.expectation {
            Some(expectation) => self.type_expected(checker, expectation),
            None => self.type_without_expectation(checker),
        }
    }

    fn type_expected(
        &self,
        checker: &mut TypeChecker,
        expectation: &Expectation,
    ) -> Result<TypedExpr, Diagnostic> {
        let span = self.expr.span();
        let hint = Some(Expectation::plain(expectation.expected));
        match self.expr.kind() {
            ExprKind::Fn(lambda) => self.type_expected_closure(checker, lambda, expectation),
            ExprKind::Call(callee, arguments) => {
                Application::new(callee, arguments, span).type_against(checker, hint)
            }
            ExprKind::Control(Control::Match(value, arms)) => {
                PatternMatch::new(value, arms, span).type_against(checker, hint)
            }
            ExprKind::Variant(binding, arguments) => {
                VariantConstruction::new(*binding, arguments, span).type_against(checker, hint)
            }
            ExprKind::LabeledVariant(binding, fields) => {
                LabeledVariantConstruction::new(*binding, fields, span).type_against(checker, hint)
            }
            _ => checker.type_child(self.expr),
        }
    }

    fn type_expected_closure(
        &self,
        checker: &mut TypeChecker,
        lambda: &Lambda,
        expectation: &Expectation,
    ) -> Result<TypedExpr, Diagnostic> {
        match checker.shallow(expectation.expected) {
            Type::Function(_, parameters, result) if parameters.len() == lambda.params.len() => {
                let context = &expectation.context;
                let expected = ExpectedFunction {
                    parameters: &parameters,
                    result: &result,
                    context: context.clone(),
                    written: matches!(context, MismatchContext::Signature { .. }),
                };
                ClosureLiteral::new(lambda, self.expr.span(), Some(expected))
                    .type_against(checker, None)
            }
            _ => checker.type_child(self.expr),
        }
    }

    fn type_without_expectation(&self, checker: &mut TypeChecker) -> Result<TypedExpr, Diagnostic> {
        let span = self.expr.span();
        match self.expr.kind() {
            ExprKind::Leaf(leaf) => self.type_leaf(checker, leaf),
            ExprKind::Fn(lambda) => {
                ClosureLiteral::new(lambda, span, None).type_against(checker, None)
            }
            ExprKind::Call(callee, arguments) => {
                Application::new(callee, arguments, span).type_against(checker, None)
            }
            ExprKind::Control(control) => self.type_control(checker, control),
            _ => self.type_nested(checker),
        }
    }

    fn type_leaf(&self, checker: &mut TypeChecker, leaf: &Leaf) -> Result<TypedExpr, Diagnostic> {
        let span = self.expr.span();
        match leaf {
            Leaf::Literal(literal) => LiteralValue::new(literal, span).type_against(checker, None),
            Leaf::Var(binding) => {
                VariableReference::new(*binding, span).type_against(checker, None)
            }
            Leaf::Quote(_) => Err(TypeProblems::quote_at_runtime(span)),
            Leaf::Rust(template) => InlineRust::new(template, span).type_against(checker, None),
        }
    }

    fn type_control(
        &self,
        checker: &mut TypeChecker,
        control: &Control,
    ) -> Result<TypedExpr, Diagnostic> {
        let span = self.expr.span();
        match control {
            Control::Block(block) => Sequence::new(block, span).type_against(checker, None),
            Control::If(test, then, otherwise) => {
                let operands = IfOperands {
                    test,
                    then,
                    otherwise,
                };
                Conditional::new(operands, span).type_against(checker, None)
            }
            Control::Match(value, arms) => {
                PatternMatch::new(value, arms, span).type_against(checker, None)
            }
        }
    }

    fn type_nested(&self, checker: &mut TypeChecker) -> Result<TypedExpr, Diagnostic> {
        let span = self.expr.span();
        match self.expr.kind() {
            ExprKind::Recur(arguments) => {
                Recurrence::new(arguments, span).type_against(checker, None)
            }
            ExprKind::Try(value) => Propagation::new(value, span).type_against(checker, None),
            ExprKind::Infer(operand) => {
                TypeTextRequest::new(operand, span).type_against(checker, None)
            }
            ExprKind::Borrow(kind, value) => {
                Borrowing::new(*kind, value, span).type_against(checker, None)
            }
            ExprKind::Deref(value) => Dereference::new(value, span).type_against(checker, None),
            ExprKind::Struct(form) => self.type_struct(checker, form),
            _ => self.type_composite(checker),
        }
    }

    fn type_struct(
        &self,
        checker: &mut TypeChecker,
        form: &StructExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        let span = self.expr.span();
        match form {
            StructExpr::New(binding, fields) => {
                StructConstruction::new(*binding, fields, span).type_against(checker, None)
            }
            StructExpr::Update(base, fields) => {
                StructUpdate::new(base, fields, span).type_against(checker, None)
            }
            StructExpr::Field(value, label) => {
                FieldAccess::new(value, label, span).type_against(checker, None)
            }
        }
    }

    fn type_composite(&self, checker: &mut TypeChecker) -> Result<TypedExpr, Diagnostic> {
        let span = self.expr.span();
        match self.expr.kind() {
            ExprKind::Variant(binding, arguments) => {
                VariantConstruction::new(*binding, arguments, span).type_against(checker, None)
            }
            ExprKind::LabeledVariant(binding, fields) => {
                LabeledVariantConstruction::new(*binding, fields, span).type_against(checker, None)
            }
            _ => CollectionCallSelection::of(self.expr).type_in(checker),
        }
    }
}
