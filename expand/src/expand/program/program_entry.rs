use crate::core::{BindingId, ModuleId};

#[derive(Clone)]
pub struct ProgramEntry {
    pub module: ModuleId,
    pub function: Option<BindingId>,
}
