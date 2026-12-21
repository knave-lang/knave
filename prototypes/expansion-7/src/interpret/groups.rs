use crate::syntax::{Diagnostic, Form};

pub trait GlobalValues {
    fn global_value(&mut self, name: &str) -> Result<Form, Diagnostic>;
}

pub trait ExpansionCallbacks {
    fn expand_call(&mut self, call: &Form) -> Result<Form, Diagnostic>;
    fn require_module(&mut self, module: &str) -> Result<(), Diagnostic>;
}

pub trait Warnings {
    fn report_warning(&mut self, warning: Diagnostic);
}

impl super::HostGroup for dyn GlobalValues {
    type Facet<'f> = dyn GlobalValues + 'f;
}

impl super::HostGroup for dyn ExpansionCallbacks {
    type Facet<'f> = dyn ExpansionCallbacks + 'f;
}

impl super::HostGroup for dyn Warnings {
    type Facet<'f> = dyn Warnings + 'f;
}
