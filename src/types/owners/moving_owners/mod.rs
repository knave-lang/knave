mod call_scope;
mod field_values;
mod followed_calls;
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
mod passed_part;
mod value_part;
mod yielded_closures;

pub use crate::types::function_uses::UseKind;
pub use held_owners::HeldOwners;
pub use moving_owner::{MovingOwner, PassingCaller};
pub use moving_owners::MovingOwners;
