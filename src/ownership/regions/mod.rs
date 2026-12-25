mod argument_lenders;
mod body_flows;
mod callee_parameters;
mod callee_visit;
#[cfg(test)]
mod checked_program;
mod covariant_parameters;
mod definition_stores;
mod definition_uses;
mod elision_search;
mod function_lending;
mod function_uses;
mod lambda_flows;
mod left_out_parameters;
mod local_borrow_calls;
mod open_functions;
mod parameter_joins;
mod region_record;
mod region_rules;
mod remembered_stores;
mod result_borrows;
mod result_held_parameters;
mod sharable_lenders;
mod shrinking_types;
mod store_sites;
mod stored_arguments;
mod value_parameters;

pub use region_record::RegionRecord;
