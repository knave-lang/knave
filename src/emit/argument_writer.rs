use super::fragment::Fragment;
use crate::types::TypedArgument;

pub(super) trait ArgumentWriter {
    fn temporary(&mut self, base: &str) -> String;

    fn lifted_argument(&mut self, argument: &TypedArgument) -> (Vec<Fragment>, TypedArgument);
}
