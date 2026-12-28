use super::fragment::Fragment;
use super::function_holder::FunctionHolder;
use super::given_local::GivenLocal;
use super::lifted_statements::LiftedStatements;
use super::preceded_function::PrecededFunction;
use crate::types::TypedArgument;

pub(super) trait ArgumentWriter {
    fn temporary(&mut self, base: &str) -> String;

    fn lifted_argument(&mut self, argument: &TypedArgument) -> (LiftedStatements, TypedArgument);

    fn statements_before(&mut self, function: &PrecededFunction) -> Vec<Fragment>;

    fn can_give_locals_to(&self, function: &PrecededFunction) -> bool;

    fn locals_given_to(&mut self, function: &PrecededFunction) -> Vec<GivenLocal>;

    fn scoped_statements_before(&mut self, function: &PrecededFunction) -> Vec<Fragment>;

    fn holder_type(&mut self, holder: &FunctionHolder) -> Option<String>;
}
