use super::expression_form::ExpressionForm;
use crate::core::{BindingKind, Control, Expr, ExprKind, Lambda, Leaf, StructExpr};
use crate::diagnostic::Diagnostic;
use crate::scope::Phase;
use crate::types::access::FactAccess;
use crate::types::body::Expectation;
use crate::types::checker::typing_session::TypingSession;
use crate::types::collections::{CollectionCall, CollectionCallSelection};
use crate::types::facts::MacroCodeTyping;
use crate::types::forms::{
    Application, Bindings, Borrowing, ClosureLiteral, Conditional, Dereference, ExpectedFunction,
    FieldAccess, IfOperands, InlineRust, LabeledVariantConstruction, LiteralValue, PatternMatch,
    Propagation, Recurrence, Sequence, ShallowResolution, StructConstruction, StructUpdate,
    TypeTextRequest, VariableReference, VariantConstruction,
};
use crate::types::problems::TypeProblems;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct FormSelection<'e> {
    expr: &'e Expr,
    expectation: Option<&'e Expectation<'e>>,
}

impl<'e> FormSelection<'e> {
    pub(in crate::types) fn of(expr: &'e Expr) -> Self {
        Self {
            expr,
            expectation: None,
        }
    }

    pub(in crate::types) fn of_expected(expr: &'e Expr, expectation: &'e Expectation<'e>) -> Self {
        Self {
            expr,
            expectation: Some(expectation),
        }
    }

    pub(in crate::types) fn type_in(
        &self,
        session: &mut TypingSession<'_>,
    ) -> Result<TypedExpr, Diagnostic> {
        match self.expr.kind() {
            ExprKind::Leaf(leaf) => self.type_leaf(session, leaf),
            ExprKind::Fn(lambda) => self.type_closure(session, lambda),
            ExprKind::Control(control) => self.type_control(session, control),
            ExprKind::Struct(form) => self.type_struct(session, form),
            ExprKind::Call(..) | ExprKind::Variant(..) | ExprKind::LabeledVariant(..) => {
                self.type_application(session)
            }
            ExprKind::Recur(_)
            | ExprKind::Try(_)
            | ExprKind::Infer(_)
            | ExprKind::Borrow(..)
            | ExprKind::Deref(_) => self.type_operation(session),
            ExprKind::Assoc(_) | ExprKind::MapAt(..) | ExprKind::PushAt(_) | ExprKind::SetAt(_) => {
                CollectionCallSelection::new(self.collection_call(), self.expr.span())
                    .type_in(session)
            }
        }
    }

    fn type_leaf(
        &self,
        session: &mut TypingSession<'_>,
        leaf: &Leaf,
    ) -> Result<TypedExpr, Diagnostic> {
        let span = self.expr.span();
        if let Some(typed) = self.type_macro_code_leaf(session, leaf) {
            return Ok(typed);
        }
        match leaf {
            Leaf::Literal(literal) => LiteralValue::new(literal, span).type_against(session, None),
            Leaf::Var(binding) => {
                VariableReference::new(*binding, span).type_against(session, None)
            }
            Leaf::Quote(_) => Err(TypeProblems::quote_at_runtime(span)),
            Leaf::Rust(template) => InlineRust::new(template, span).type_against(session, None),
        }
    }

    fn type_macro_code_leaf(
        &self,
        session: &mut TypingSession<'_>,
        leaf: &Leaf,
    ) -> Option<TypedExpr> {
        if session.collected().checking_facts.phase == Phase::Runtime {
            return None;
        }
        let typing = MacroCodeTyping::at(self.expr.span());
        match leaf {
            Leaf::Literal(literal) => Some(typing.literal(session, literal)),
            Leaf::Quote(datum) => Some(typing.quote(datum)),
            Leaf::Var(binding) => match session.binding_kind(*binding) {
                BindingKind::CodeBuiltin(builtin) => Some(typing.builtin(builtin)),
                _ => None,
            },
            Leaf::Rust(_) => None,
        }
    }

    fn type_closure(
        &self,
        session: &mut TypingSession<'_>,
        lambda: &Lambda,
    ) -> Result<TypedExpr, Diagnostic> {
        let shape = (self.expectation).map(|expectation| session.shallow(expectation.expected));
        let expected = (shape.as_ref()).and_then(|shape| self.expected_function(lambda, shape));
        ClosureLiteral::new(lambda, self.expr.span(), expected).type_against(session, None)
    }

    fn expected_function<'s>(
        &self,
        lambda: &Lambda,
        shape: &'s Type,
    ) -> Option<ExpectedFunction<'s>> {
        let expectation = self.expectation?;
        match shape {
            Type::Function(_, parameters, result) if parameters.len() == lambda.params.len() => {
                Some(ExpectedFunction {
                    parameters,
                    result,
                    context: expectation.context.clone(),
                    origin: expectation.origin,
                    extent_of_parts: expectation.extent_of_parts(),
                })
            }
            _ => None,
        }
    }

    fn type_control(
        &self,
        session: &mut TypingSession<'_>,
        control: &Control,
    ) -> Result<TypedExpr, Diagnostic> {
        let span = self.expr.span();
        match control {
            Control::Block(block) => Sequence::new(block, span).type_against(session, None),
            Control::If(test, then, otherwise) => {
                let operands = IfOperands {
                    test,
                    then,
                    otherwise,
                };
                Conditional::new(operands, span).type_against(session, None)
            }
            Control::Match(value, arms) => {
                PatternMatch::new(value, arms, span).type_against(session, self.hint())
            }
        }
    }

    fn type_struct(
        &self,
        session: &mut TypingSession<'_>,
        form: &StructExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        let span = self.expr.span();
        match form {
            StructExpr::New(binding, fields) => {
                StructConstruction::new(*binding, fields, span).type_against(session, None)
            }
            StructExpr::Update(base, fields) => {
                StructUpdate::new(base, fields, span).type_against(session, None)
            }
            StructExpr::Field(value, label) => {
                FieldAccess::new(value, label, span).type_against(session, None)
            }
        }
    }

    fn type_application(&self, session: &mut TypingSession<'_>) -> Result<TypedExpr, Diagnostic> {
        let span = self.expr.span();
        match self.expr.kind() {
            ExprKind::Call(callee, arguments) => {
                Application::new(callee, arguments, span).type_against(session, self.hint())
            }
            ExprKind::Variant(binding, arguments) => {
                VariantConstruction::new(*binding, arguments, span)
                    .type_against(session, self.hint())
            }
            ExprKind::LabeledVariant(binding, fields) => {
                LabeledVariantConstruction::new(*binding, fields, span)
                    .type_against(session, self.hint())
            }
            _ => unreachable!("`type_in` passes only applications"),
        }
    }

    fn hint(&self) -> Option<Expectation<'e>> {
        self.expectation.map(Expectation::without_context)
    }

    fn type_operation(&self, session: &mut TypingSession<'_>) -> Result<TypedExpr, Diagnostic> {
        let span = self.expr.span();
        match self.expr.kind() {
            ExprKind::Recur(arguments) => {
                Recurrence::new(arguments, span).type_against(session, None)
            }
            ExprKind::Try(value) => Propagation::new(value, span).type_against(session, None),
            ExprKind::Infer(operand) => {
                TypeTextRequest::new(operand, span).type_against(session, None)
            }
            ExprKind::Borrow(kind, value) => {
                Borrowing::new(*kind, value, span).type_against(session, None)
            }
            ExprKind::Deref(value) => Dereference::new(value, span).type_against(session, None),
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
