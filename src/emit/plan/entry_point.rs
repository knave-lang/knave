use crate::core::BindingId;

pub(in crate::emit) struct EntryPoint {
    function: Option<BindingId>,
    body_name: Option<String>,
}

impl EntryPoint {
    pub fn new(function: Option<BindingId>) -> Self {
        Self {
            function,
            body_name: None,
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

    pub fn body_name(&self) -> Option<&str> {
        self.body_name.as_deref()
    }

    pub fn name_body(&mut self, body_name: Option<String>) {
        self.body_name = body_name;
    }
}
