use super::bound_origins::{BoundOrigin, BoundOrigins};
use crate::diagnostic::{Diagnostic, Label};
use crate::source::Span;
use crate::types::copy::copying_use::CopyingUse;

pub(in crate::types) struct BoundOriginProblems;

impl BoundOriginProblems {
    pub(in crate::types) fn annotate(diagnostic: Diagnostic, origins: &BoundOrigins) -> Diagnostic {
        let fault = diagnostic.primary().span();
        let labeled = (origins.as_slice().iter())
            .filter(|origin| !origin.encloses(fault))
            .fold(diagnostic, Self::with_origin_label);
        match origins.as_slice().first() {
            Some(BoundOrigin::BorrowCopied(_) | BoundOrigin::Copied(CopyingUse::Again(_))) => {
                labeled.with_help(Self::clone_copied_help())
            }
            Some(BoundOrigin::Copied(CopyingUse::BesideChange(_))) => {
                labeled.with_help(Self::clone_at_use_help())
            }
            Some(
                BoundOrigin::Copied(CopyingUse::ChangeInLoop(_))
                | BoundOrigin::ImplBody(_)
                | BoundOrigin::Included(_)
                | BoundOrigin::InferredRead(_),
            )
            | None => labeled,
        }
    }

    fn with_origin_label(diagnostic: Diagnostic, origin: &BoundOrigin) -> Diagnostic {
        match origin {
            BoundOrigin::BorrowCopied(copied) => {
                diagnostic.with_label(Self::borrow_copied(*copied))
            }
            BoundOrigin::Copied(copying) => diagnostic.with_label(Self::copied(*copying)),
            BoundOrigin::ImplBody(needed) => {
                diagnostic.with_label(Self::needed_by_impl_body(*needed))
            }
            BoundOrigin::InferredRead(read) => diagnostic.with_label(Self::read_here(read.read())),
            BoundOrigin::Included(_) => diagnostic,
        }
    }

    fn borrow_copied(span: Span) -> Label {
        Label::new(span, "this copies the borrowed value")
    }

    fn copied(copying: CopyingUse) -> Label {
        let message = match copying {
            CopyingUse::Again(_) => "this use copies the value again",
            CopyingUse::BesideChange(_) => {
                "this use takes the caller's value, which the function also changes"
            }
            CopyingUse::ChangeInLoop(_) => {
                "this changes the caller's value, which the loop also replaces"
            }
        };
        Label::new(copying.span(), message)
    }

    fn needed_by_impl_body(span: Span) -> Label {
        Label::new(span, "the body of the impl needs it here")
    }

    fn read_here(span: Span) -> Label {
        Label::new(span, "this read of an unknown struct needs the field")
    }

    fn clone_at_use_help() -> String {
        "to change a value that is not `copy`, write `(clone ...)` around this use in the function"
            .to_string()
    }

    fn clone_copied_help() -> String {
        "to copy a value that is not `copy`, write `(clone ...)` around it".to_string()
    }
}
