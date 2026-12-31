use crate::ownership::MatchedOwners;
use crate::ownership::loans::call_rules::call_arguments::CallArguments;
use crate::types::{PassedCall, TypedExpr};

pub enum AdmittedOwners<'r> {
    Every,
    OfAMatch {
        owners: &'r MatchedOwners<'r>,
        calls: &'r CallArguments<'r>,
    },
}

impl AdmittedOwners<'_> {
    pub fn include(&self, temporary: &TypedExpr) -> bool {
        match self {
            Self::Every => true,
            Self::OfAMatch { owners, .. } => owners.include(temporary),
        }
    }

    pub fn are_absent_from(&self, operand: &TypedExpr, lender: &TypedExpr) -> bool {
        match self {
            Self::Every => false,
            Self::OfAMatch { calls, .. } => Self::is_deferred(operand, lender, calls),
        }
    }

    fn is_deferred(operand: &TypedExpr, lender: &TypedExpr, calls: &CallArguments<'_>) -> bool {
        PassedCall::of(lender).is_some_and(|call| {
            (call.arguments.iter())
                .position(|argument| std::ptr::eq(&argument.value, operand))
                .is_some_and(|position| calls.defers(call.callee, position))
        })
    }
}
