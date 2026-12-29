use crate::types::SuggestedType;

pub struct ChangingFunctionValue<'a> {
    pub function: &'a str,
    pub param: &'a str,
    pub expected: String,
    pub found: String,
    pub by_value: SuggestedType,
}
