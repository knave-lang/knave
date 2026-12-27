use super::fragment::Fragment;
use super::function_holder::FunctionHolder;
use crate::types::TypedArgument;

pub(super) trait ArgumentWriter {
    fn temporary(&mut self, base: &str) -> String;

    fn lifted_argument(&mut self, argument: &TypedArgument) -> (Vec<Fragment>, TypedArgument);

    fn function_after_statements(
        &mut self,
        argument: &TypedArgument,
    ) -> Option<(Vec<Fragment>, TypedArgument)>;

    fn holder_type(&mut self, holder: &FunctionHolder) -> Option<String>;
}
