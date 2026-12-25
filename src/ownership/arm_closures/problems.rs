use super::arm_conflict::ArmConflict;
use super::closure_identity::ClosureIdentity;
use super::literal_capture::LiteralCapture;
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
        (conflict.functions().iter()).find_map(|function| Self::own_type(function.identity()))
    }

    fn own_type(identity: &ClosureIdentity<'_>) -> Option<&'static str> {
        match identity {
            ClosureIdentity::PlainFunction
            | ClosureIdentity::NamedFunction(_)
            | ClosureIdentity::FunctionPointer => None,
            ClosureIdentity::BorrowedFunction => {
                Some("a borrow of a function has another type than the function")
            }
            ClosureIdentity::Literal(literal) => match literal.capture() {
                LiteralCapture::Local(_) => {
                    Some("a closure that captures a value has a type of its own")
                }
                LiteralCapture::Nothing | LiteralCapture::Unsettled => None,
            },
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
            | ClosureIdentity::FunctionPointer => "this is a plain function".to_owned(),
            ClosureIdentity::BorrowedFunction => {
                "this function is borrowed from a parameter".to_owned()
            }
            ClosureIdentity::Literal(literal) => self.literal(literal.capture()),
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

    fn literal(&self, capture: LiteralCapture) -> String {
        match capture {
            LiteralCapture::Nothing => "this closure captures nothing".to_owned(),
            LiteralCapture::Local(local) => format!("this closure captures `{}`", self.name(local)),
            LiteralCapture::Unsettled => {
                "this closure has another type than the other function".to_owned()
            }
        }
    }

    fn name(&self, binding: BindingId) -> &'p str {
        self.bindings.get(binding).name()
    }
}
