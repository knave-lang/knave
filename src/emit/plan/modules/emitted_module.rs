use crate::core::ModuleId;

pub struct EmittedModule {
    pub id: ModuleId,
    pub segments: Vec<String>,
}
