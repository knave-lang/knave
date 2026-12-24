use std::ptr;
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
    pub fn conflicts_with(&self, other: &Self) -> bool {
        self.is_distinct_from(other) && !(self.becomes_a_pointer() && other.becomes_a_pointer())
    }

    pub fn is_distinct_from(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::PlainFunction, Self::PlainFunction)
            | (Self::FunctionPointer, Self::FunctionPointer)
            | (
                Self::BorrowedFunction | Self::ClosureParameter(_),
                Self::BorrowedFunction | Self::ClosureParameter(_),
            ) => false,
            (Self::NamedFunction(function), Self::NamedFunction(other)) => function != other,
            (Self::Literal(literal), Self::Literal(other)) => !ptr::eq(*literal, *other),
            (Self::Parameter(parameter), Self::Parameter(other)) => parameter != other,
            (Self::Returned(returned), Self::Returned(other)) => {
                !Rc::ptr_eq(returned, other)
                    && returned.is_distinct_from(other, Self::conflicts_with)
            }
            _ => true,
        }
    }

    pub fn joined(&self, other: &Self) -> Self {
        match (self, other) {
            _ if !self.is_distinct_from(other) => self.clone(),
            (Self::FunctionPointer, _) | (_, Self::FunctionPointer) => Self::FunctionPointer,
            _ => Self::PlainFunction,
        }
    }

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

    fn becomes_a_pointer(&self) -> bool {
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

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use rustc_hash::FxHashMap;

    use super::ClosureIdentity;
    use crate::core::BindingId;
    use crate::ownership::arm_closures::returned_closure::ReturnedClosure;

    struct SharedClosures;

    impl SharedClosures {
        const DEPTH_THAT_NO_WALK_OF_EVERY_PATH_FINISHES: usize = 64;

        fn nested() -> ClosureIdentity<'static> {
            (0..Self::DEPTH_THAT_NO_WALK_OF_EVERY_PATH_FINISHES)
                .fold(ClosureIdentity::PlainFunction, |passed, _| {
                    Self::returned(vec![Some(passed.clone()), Some(passed)])
                })
        }

        fn returned(passed: Vec<Option<ClosureIdentity<'static>>>) -> ClosureIdentity<'static> {
            ClosureIdentity::Returned(Rc::new(ReturnedClosure {
                function: BindingId::from_index(0),
                type_arguments: FxHashMap::default(),
                passed,
            }))
        }
    }

    #[test]
    fn a_closure_shared_at_every_level_is_compared_once() {
        let shared = SharedClosures::nested();
        assert!(!shared.conflicts_with(&shared.clone()));
    }
}
