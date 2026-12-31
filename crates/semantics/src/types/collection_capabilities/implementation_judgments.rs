use crate::types::implementation_check::ImplementationCheck;

pub(in crate::types) trait ImplementationJudgments {
    fn implementation_check(&self) -> ImplementationCheck<'_>;
}
