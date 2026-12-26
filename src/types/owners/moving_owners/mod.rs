mod call_scope;
mod closure_visit;
mod entered_calls;
mod field_values;
mod group_path;
mod held_owners;
mod local_bindings;
mod moved_bindings;
mod moving_owner;
#[allow(clippy::module_inception)]
mod moving_owners;
mod owner_parameters;
mod owner_pass;
mod owner_passes;
mod owner_search;
mod part_types;
mod passed_parts;
mod scoped_call;
mod value_part;
mod value_sources;
mod visited_calls;
mod yielded_closures;

pub use crate::types::function_uses::UseKind;
pub use held_owners::HeldOwners;
pub use moving_owner::{MovingOwner, PassingCaller};
pub use moving_owners::MovingOwners;
