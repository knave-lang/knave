use super::fragment::Fragment;
use super::function_holder::FunctionHolder;
use super::lifted_statements::LiftedStatements;
use super::preceded_function::PrecededFunction;
use crate::types::TypedArgument;

pub(super) trait ArgumentWriter {
    fn temporary(&mut self, base: &str) -> String;

    fn lifted_argument(&mut self, argument: &TypedArgument) -> (LiftedStatements, TypedArgument);

    fn statements_before(&mut self, function: &PrecededFunction) -> Vec<Fragment>;

    fn scoped_statements_before(&mut self, function: &PrecededFunction) -> Vec<Fragment>;

    fn holder_type(&mut self, holder: &FunctionHolder) -> Option<String>;
}
