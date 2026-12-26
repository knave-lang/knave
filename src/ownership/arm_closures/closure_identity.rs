use std::rc::Rc;

use super::closure_literal::ClosureLiteral;
use super::returned_closure::ReturnedClosure;
use crate::core::BindingId;

#[derive(Clone)]
pub enum ClosureIdentity<'p> {
    PlainFunction,
    NamedFunction(BindingId),
    ChangingFunction(BindingId),
    StoredFunction,
    FunctionPointer,
    BorrowedFunction,
    Literal(ClosureLiteral<'p>),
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
            Self::PlainFunction
            | Self::NamedFunction(_)
            | Self::ChangingFunction(_)
            | Self::StoredFunction
            | Self::Literal(_) => false,
        }
    }

    pub fn becomes_a_pointer(&self) -> bool {
        match self {
            Self::PlainFunction
            | Self::NamedFunction(_)
            | Self::ChangingFunction(_)
            | Self::StoredFunction
            | Self::FunctionPointer => true,
            Self::Literal(literal) => literal.captured().is_none(),
            Self::BorrowedFunction
            | Self::Parameter(_)
            | Self::ClosureParameter(_)
            | Self::Returned(_) => false,
        }
    }

    pub fn joins_a_stored_function(&self) -> bool {
        self.becomes_a_pointer()
            && !matches!(self, Self::ChangingFunction(_) | Self::FunctionPointer)
    }

    pub fn joins_as_a_pointer(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::StoredFunction, function) | (function, Self::StoredFunction) => {
                function.joins_a_stored_function()
            }
            _ => self.becomes_a_pointer() && other.becomes_a_pointer(),
        }
    }
}
