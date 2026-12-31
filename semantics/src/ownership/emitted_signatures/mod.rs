mod emitted_ties;
mod function_locals;
mod function_type_ties;
mod kept_by_result;
mod kept_part;
mod method_ties;
mod passed_function_ties;
mod reached_variables;
mod returned_parameters;

pub use emitted_ties::EmittedTies;
pub use function_locals::FunctionLocals;
pub use kept_by_result::KeptByResult;
pub use kept_part::KeptPart;
pub use passed_function_ties::PassedFunctionTies;
