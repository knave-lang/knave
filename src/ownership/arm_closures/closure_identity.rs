use std::rc::Rc;

use super::returned_closure::ReturnedClosure;
use crate::core::BindingId;
use crate::ownership::subtree::Subtree;
use crate::types::TypedExpr;

#[derive(Clone)]
pub enum ClosureIdentity<'p> {
    PlainFunction,
    NamedFunction(BindingId),
    FunctionPointer,
    BorrowedFunction,
    Literal(&'p TypedExpr),
    Parameter(BindingId),
    ClosureParameter(BindingId),
    Returned(Rc<ReturnedClosure<ClosureIdentity<'p>>>),
}

impl ClosureIdentity<'_> {
    pub fn gives_its_written_result(&self) -> bool {
        match self {
            Self::FunctionPointer
            | Self::BorrowedFunction
            | Self::Parameter(_)
            | Self::ClosureParameter(_)
            | Self::Returned(_) => true,
            Self::PlainFunction | Self::NamedFunction(_) | Self::Literal(_) => false,
        }
    }

    pub fn becomes_a_pointer(&self) -> bool {
        match self {
            Self::PlainFunction | Self::NamedFunction(_) | Self::FunctionPointer => true,
            Self::Literal(literal) => Subtree::first_capture(literal).is_none(),
            Self::BorrowedFunction
            | Self::Parameter(_)
            | Self::ClosureParameter(_)
            | Self::Returned(_) => false,
        }
    }
}
