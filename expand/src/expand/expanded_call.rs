use super::macro_origin::MacroOrigin;
use crate::core::{BindingId, ModuleId};
use crate::scope::Scope;

pub struct ExpandedCall<'c> {
    pub binding: BindingId,
    pub calling_module: Option<ModuleId>,
    pub defining_module: Option<ModuleId>,
    pub written_by: Option<Scope>,
    pub head_writer: Option<Scope>,
    pub origin: &'c MacroOrigin,
}
