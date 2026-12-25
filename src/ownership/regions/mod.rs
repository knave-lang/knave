mod body_flows;
mod callee_parameters;
mod callee_ties;
mod callee_visit;
#[cfg(test)]
mod checked_program;
mod covered_functions;
mod definition_stores;
mod generic_stores;
mod lambda_flows;
mod left_out_parameters;
mod local_borrow_calls;
mod matched_part;
mod nested_aliases;
mod parameter_joins;
mod parameter_ties;
mod reference_flows;
mod region_record;
mod region_rules;
mod result_borrows;
mod result_held_parameters;
mod store_sites;
mod stored_arguments;
mod tied_parameters;

pub use region_record::RegionRecord;
