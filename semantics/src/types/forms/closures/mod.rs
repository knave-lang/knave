#[cfg(test)]
mod closure_fixture;
mod closure_literal;
mod expected_function;
mod function_value_wrapping;

#[cfg(test)]
use closure_fixture::ClosureFixture;
pub(super) use closure_literal::ClosureLiteral;
pub(super) use expected_function::ExpectedFunction;
