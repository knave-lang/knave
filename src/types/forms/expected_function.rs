use crate::types::problems::MismatchContext;
use crate::types::ty::Type;

pub(in crate::types) struct ExpectedFunction<'a> {
    pub parameters: &'a [Type],
    pub result: &'a Type,
    pub context: MismatchContext,
    pub written: bool,
}
