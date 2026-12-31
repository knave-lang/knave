use knave_expand::mangle::NameMangler;

use crate::core::BindingId;
use crate::types::{TraitMethodInfo, TypedProgram};

pub(super) struct TraitMethod<'p> {
    info: &'p TraitMethodInfo,
    written_name: String,
}

impl<'p> TraitMethod<'p> {
    pub(super) fn of(program: &'p TypedProgram, binding: BindingId) -> Option<Self> {
        let info = program.declarations.traits().methods().get(&binding)?;
        Some(Self {
            info,
            written_name: Self::written_name_of(program, binding),
        })
    }

    pub(super) fn written_name_of(program: &TypedProgram, binding: BindingId) -> String {
        NameMangler::value(program.bindings.get(binding).name())
    }

    pub(super) fn info(&self) -> &'p TraitMethodInfo {
        self.info
    }

    pub(super) fn written_name(&self) -> &str {
        &self.written_name
    }
}
