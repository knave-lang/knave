mod body_flows;
mod callee_parameters;
mod callee_visit;
mod capture_reach;
#[cfg(test)]
mod checked_program;
mod closure_ties;
mod definition_stores;
mod escaping_borrows;
mod kept_borrow_rules;
mod lambda_flows;
mod left_out_parameters;
mod lending_parameters;
mod local_borrow_calls;
mod local_mentions;
mod parameter_joins;
mod propagated_errors;
mod region_record;
mod region_rules;
mod result_borrows;
mod result_held_parameters;
mod store_sites;
mod stored_arguments;
mod storing_types;
mod untraced_stores;
mod user_rust;

pub use region_record::RegionRecord;
