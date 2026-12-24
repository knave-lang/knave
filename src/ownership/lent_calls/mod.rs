mod binder_sources;
mod call_arguments;
mod called_closures;
mod double_borrows;
mod held_lends;
mod holding_locals;
mod kept_functions;
mod lend_flows;
mod lent_arguments;
mod lent_fields;
mod lent_roots;
mod settled_types;
mod stranded_calls;
mod stranded_lends;
mod stranded_result;
mod stranded_values;
mod stranding;

pub use stranded_lends::StrandedLends;
