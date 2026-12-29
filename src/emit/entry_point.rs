use crate::core::BindingId;

pub struct EntryPoint {
    function: Option<BindingId>,
    body_name: Option<String>,
}

impl EntryPoint {
    const RUST_NAME: &'static str = "main";

    pub fn new(function: Option<BindingId>, body_name: Option<String>) -> Self {
        Self {
            function,
            body_name,
        }
    }

    pub fn function(&self) -> Option<BindingId> {
        self.function
    }

    pub fn is(&self, binding: BindingId) -> bool {
        self.function == Some(binding)
    }

    pub fn is_result_main(&self, binding: BindingId) -> bool {
        self.is(binding) && self.body_name.is_some()
    }

    pub fn rust_name(&self) -> &str {
        self.body_name.as_deref().unwrap_or(Self::RUST_NAME)
    }
}
