use crate::types::{Type, TypedArgument};

#[derive(Clone, Copy)]
pub struct TiedCall<'c> {
    pub arguments: &'c [TypedArgument],
    pub declared: &'c [Type],
}
