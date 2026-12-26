use super::arm_conflict::ArmConflict;
use super::closure_identity::ClosureIdentity;
use super::closure_literal::ClosureLiteral;
use crate::core::{BindingArena, BindingId};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::types::{TypedControl, TypedExprKind};

pub struct ArmClosureProblems<'p> {
    bindings: &'p BindingArena,
}

impl<'p> ArmClosureProblems<'p> {
    pub fn new(bindings: &'p BindingArena) -> Self {
        Self { bindings }
    }

    pub fn different_functions(&self, conflict: &ArmConflict<'_>) -> Diagnostic {
        let arms = match conflict.choice().kind {
            TypedExprKind::Control(TypedControl::Match(_)) => "arms",
            _ => "branches",
        };
        let diagnostic = Diagnostic::error(
            DiagnosticCode::DIFFERENT_CLOSURES,
            format!("the {arms} give functions of different types"),
            Label::new(
                conflict.choice().span,
                "one value cannot have the types of both functions",
            ),
        );
        let labeled = (conflict.functions().iter()).fold(diagnostic, |diagnostic, function| {
            let description = self.description(function.identity());
            diagnostic.with_label(Label::new(function.span(), description))
        });
        (Self::reason(conflict).into_iter())
            .fold(labeled, Diagnostic::with_note)
            .with_help(format!(
                "make the choice inside one closure, so that the {arms} give results instead of functions"
            ))
    }

    fn reason(conflict: &ArmConflict<'_>) -> Option<&'static str> {
        let functions = conflict.functions();
        (functions.iter())
            .find_map(|function| Self::own_type(function.identity()))
            .or_else(|| {
                (functions.iter())
                    .any(|function| matches!(function.identity(), ClosureIdentity::StoredFunction))
                    .then_some("a function that comes out of a constructor call has another type than a function with a written `fn` type")
            })
    }

    fn own_type(identity: &ClosureIdentity<'_>) -> Option<&'static str> {
        match identity {
            ClosureIdentity::PlainFunction
            | ClosureIdentity::NamedFunction(_)
            | ClosureIdentity::StoredFunction
            | ClosureIdentity::FunctionPointer => None,
            ClosureIdentity::ChangingFunction(_) => Some(
                "a function that changes its argument takes a mutable borrow, so it has another type than a function that takes a value",
            ),
            ClosureIdentity::BorrowedFunction => {
                Some("a borrow of a function has another type than the function")
            }
            ClosureIdentity::Literal(literal) => literal
                .captured()
                .map(|_| "a closure that captures a value has a type of its own"),
            ClosureIdentity::Parameter(_) => {
                Some("each function parameter has a type of its own, which the caller chooses")
            }
            ClosureIdentity::ClosureParameter(_) => Some(
                "a closure takes a function parameter as a borrow, and a borrow of a function has another type than the function",
            ),
            ClosureIdentity::Returned(_) => {
                Some("a closure that a call returns has a type of its own")
            }
        }
    }

    fn description(&self, identity: &ClosureIdentity<'_>) -> String {
        match identity {
            ClosureIdentity::PlainFunction
            | ClosureIdentity::NamedFunction(_)
            | ClosureIdentity::FunctionPointer
            | ClosureIdentity::StoredFunction
            | ClosureIdentity::BorrowedFunction => Self::origin(identity).to_owned(),
            ClosureIdentity::ChangingFunction(function) => {
                format!("`{}` changes its argument", self.name(*function))
            }
            ClosureIdentity::Literal(literal) => self.literal(literal),
            ClosureIdentity::Parameter(parameter) => {
                format!("the caller chooses the type of `{}`", self.name(*parameter))
            }
            ClosureIdentity::ClosureParameter(parameter) => format!(
                "each call can pass a different function as `{}`",
                self.name(*parameter)
            ),
            ClosureIdentity::Returned(returned) => {
                format!(
                    "`{}` returns this closure with a type of its own",
                    self.name(returned.function())
                )
            }
        }
    }

    fn origin(identity: &ClosureIdentity<'_>) -> &'static str {
        match identity {
            ClosureIdentity::StoredFunction => "this function comes out of a constructor call",
            ClosureIdentity::BorrowedFunction => "this function is borrowed from a parameter",
            _ => "this is a plain function",
        }
    }

    fn literal(&self, literal: &ClosureLiteral<'_>) -> String {
        match literal.captured() {
            Some(local) => format!("this closure captures `{}`", self.name(local)),
            None => "this closure captures nothing".to_owned(),
        }
    }

    fn name(&self, binding: BindingId) -> &'p str {
        self.bindings.get(binding).name()
    }
}
