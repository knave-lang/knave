use std::rc::Rc;

use super::closure_literal::ClosureLiteral;
use super::literal_capture::LiteralCapture;
use super::returned_closure::ReturnedClosure;
use crate::core::BindingId;

#[derive(Clone)]
pub enum ClosureIdentity<'p> {
    PlainFunction,
    NamedFunction(BindingId),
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
            Self::PlainFunction | Self::NamedFunction(_) | Self::Literal(_) => false,
        }
    }

    pub fn becomes_a_pointer(&self) -> bool {
        match self {
            Self::PlainFunction | Self::NamedFunction(_) | Self::FunctionPointer => true,
            Self::Literal(literal) => !matches!(literal.capture(), LiteralCapture::Local(_)),
            Self::BorrowedFunction
            | Self::Parameter(_)
            | Self::ClosureParameter(_)
            | Self::Returned(_) => false,
        }
    }
}
