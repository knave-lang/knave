use std::rc::Rc;

use knave_expand::mangle::NameMangler;

use crate::core::{BindingArena, BindingId, BindingInfo, BindingKind, Keyword};
use crate::types::obligations::Implementor;
use crate::types::traits::LoweredRows;
use crate::types::traits::RustTrait;

pub(in crate::types) struct FieldTrait {
    field: Rc<str>,
    implementors: Vec<(BindingId, Implementor)>,
}

impl FieldTrait {
    pub(in crate::types) fn new(
        field: Rc<str>,
        implementors: Vec<(BindingId, Implementor)>,
    ) -> Self {
        Self {
            field,
            implementors,
        }
    }

    pub(in crate::types) fn rust_name(field: &str) -> String {
        NameMangler::type_name(&format!("has-{field}"))
    }

    pub(in crate::types) fn binding_info(&self, bindings: &BindingArena) -> BindingInfo {
        let module = (self.implementors.first())
            .and_then(|(owner, _)| bindings.get(*owner).kind().defining_module())
            .expect("a field trait has an implementing struct in a module");
        let name = format!("has {}{}", Keyword::MARKER, self.field);
        BindingInfo::new(name.into(), BindingKind::Trait(module), None)
    }

    pub(in crate::types) fn into_rust_trait(self) -> (Rc<str>, RustTrait) {
        let implementors = self
            .implementors
            .into_iter()
            .map(|(_, implementor)| implementor);
        let rows = LoweredRows::new(implementors.collect(), Vec::new());
        let path = Self::rust_name(&self.field);
        let read = NameMangler::type_name(&self.field);
        (
            self.field,
            RustTrait::field_read(path.into(), read.into(), rows),
        )
    }
}
