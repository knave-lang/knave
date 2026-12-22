use super::checker::TypeChecker;
use super::collection_call::CollectionCall;
use super::collection_call_selection::CollectionCallSelection;
use super::expectation::Expectation;
use super::forms::{
    Application, Borrowing, ClosureLiteral, Conditional, Dereference, ExpectedFunction,
    ExpressionForm, FieldAccess, IfOperands, InlineRust, LabeledVariantConstruction, LiteralValue,
    PatternMatch, Propagation, Recurrence, Sequence, ShallowResolution, StructConstruction,
    StructUpdate, TypeTextRequest, VariableReference, VariantConstruction,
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
        match self.expr.kind() {
            ExprKind::Leaf(leaf) => self.type_leaf(checker, leaf),
            ExprKind::Fn(lambda) => self.type_closure(checker, lambda),
            ExprKind::Control(control) => self.type_control(checker, control),
            ExprKind::Struct(form) => self.type_struct(checker, form),
            ExprKind::Call(..) | ExprKind::Variant(..) | ExprKind::LabeledVariant(..) => {
                self.type_application(checker)
            }
            ExprKind::Recur(_)
            | ExprKind::Try(_)
            | ExprKind::Infer(_)
            | ExprKind::Borrow(..)
            | ExprKind::Deref(_) => self.type_operation(checker),
            ExprKind::Assoc(_) | ExprKind::MapAt(..) | ExprKind::PushAt(_) | ExprKind::SetAt(_) => {
                CollectionCallSelection::new(self.collection_call(), self.expr.span())
                    .type_in(checker)
            }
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

    fn type_closure(
        &self,
        checker: &mut TypeChecker,
        lambda: &Lambda,
    ) -> Result<TypedExpr, Diagnostic> {
        let shape = (self.expectation).map(|expectation| checker.shallow(expectation.expected));
        let expected = (shape.as_ref()).and_then(|shape| self.expected_function(lambda, shape));
        ClosureLiteral::new(lambda, self.expr.span(), expected).type_against(checker, None)
    }

    fn expected_function<'s>(
        &self,
        lambda: &Lambda,
        shape: &'s Type,
    ) -> Option<ExpectedFunction<'s>> {
        let context = self.expectation?.context.clone();
        match shape {
            Type::Function(_, parameters, result) if parameters.len() == lambda.params.len() => {
                Some(ExpectedFunction {
                    parameters,
                    result,
                    written: matches!(context, MismatchContext::Signature { .. }),
                    context,
                })
            }
            _ => None,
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
                PatternMatch::new(value, arms, span).type_against(checker, self.hint())
            }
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

    fn type_application(&self, checker: &mut TypeChecker) -> Result<TypedExpr, Diagnostic> {
        let span = self.expr.span();
        match self.expr.kind() {
            ExprKind::Call(callee, arguments) => {
                Application::new(callee, arguments, span).type_against(checker, self.hint())
            }
            ExprKind::Variant(binding, arguments) => {
                VariantConstruction::new(*binding, arguments, span)
                    .type_against(checker, self.hint())
            }
            ExprKind::LabeledVariant(binding, fields) => {
                LabeledVariantConstruction::new(*binding, fields, span)
                    .type_against(checker, self.hint())
            }
            _ => unreachable!("`type_in` passes only applications"),
        }
    }

    fn hint(&self) -> Option<Expectation<'e>> {
        self.expectation
            .map(|expectation| Expectation::plain(expectation.expected))
    }

    fn type_operation(&self, checker: &mut TypeChecker) -> Result<TypedExpr, Diagnostic> {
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
            _ => unreachable!("`type_in` passes only operations"),
        }
    }

    fn collection_call(&self) -> CollectionCall<'e> {
        match self.expr.kind() {
            ExprKind::Assoc(path) => CollectionCall::Assoc(path),
            ExprKind::MapAt(operation, value, arguments) => {
                CollectionCall::MapAt(*operation, value, arguments)
            }
            ExprKind::PushAt(push) => CollectionCall::PushAt(push),
            ExprKind::SetAt(path) => CollectionCall::SetAt(path),
            _ => unreachable!("`type_in` passes only collection calls"),
        }
    }
}
