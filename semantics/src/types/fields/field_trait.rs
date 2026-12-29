use std::rc::Rc;

use knave_expand::mangle::NameMangler;

use super::field_implementor::FieldImplementor;
use super::field_rows::FieldRows;
use super::shared_field::SharedField;
use crate::core::{BindingArena, BindingId, BindingInfo, BindingKind, Keyword};
use crate::types::traits::RustTrait;

pub(in crate::types) struct FieldTrait {
    field: Rc<str>,
    implementors: Box<[FieldImplementor]>,
}

impl FieldTrait {
    pub(in crate::types) fn new(field: Rc<str>, implementors: Box<[FieldImplementor]>) -> Self {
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
            .and_then(|implementor| bindings.get(implementor.owner()).kind().defining_module())
            .expect("a field trait has an implementing struct in a module");
        let name = format!("has {}{}", Keyword::MARKER, self.field);
        BindingInfo::new(name.into(), BindingKind::Trait(module), None)
    }

    pub(in crate::types) fn shared_as(&self, trait_binding: BindingId) -> SharedField {
        let declarers = (self.implementors.iter()).map(FieldImplementor::owner);
        SharedField::new(trait_binding, declarers.collect())
    }

    pub(in crate::types) fn into_rust_trait(self) -> (Rc<str>, RustTrait) {
        let rows = FieldRows::new(self.implementors);
        let path = Self::rust_name(&self.field);
        let read = NameMangler::type_name(&self.field);
        (
            self.field,
            RustTrait::field_read(path.into(), read.into(), rows),
        )
    }
}
