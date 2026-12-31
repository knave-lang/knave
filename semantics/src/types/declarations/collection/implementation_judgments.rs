use crate::types::traits::ImplementationCheck;

pub(in crate::types) trait ImplementationJudgments {
    fn implementation_check(&self) -> ImplementationCheck<'_>;
}
