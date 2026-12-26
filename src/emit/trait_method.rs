use knave_expand::mangle::NameMangler;

use crate::core::BindingId;
use crate::types::{TraitMethodInfo, TypedProgram};

pub(super) struct TraitMethod<'p> {
    info: &'p TraitMethodInfo,
    rust_name: String,
}

impl<'p> TraitMethod<'p> {
    pub(super) fn of(program: &'p TypedProgram, binding: BindingId) -> Option<Self> {
        let info = program.declarations.traits().methods().get(&binding)?;
        Some(Self {
            info,
            rust_name: NameMangler::value(program.bindings.get(binding).name()),
        })
    }

    pub(super) fn info(&self) -> &'p TraitMethodInfo {
        self.info
    }

    pub(super) fn rust_name(&self) -> &str {
        &self.rust_name
    }
}
