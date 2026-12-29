use knave_expand::mangle::NameMangler;

use crate::core::{BindingId, ModuleId};
use crate::emit::item_visibilities::ItemVisibilities;
use crate::emit::plan::item_info::ItemInfo;
use crate::emit::plan::item_kind::ItemKind;
use crate::emit::plan::planned_definitions::PlannedDefinitions;
use crate::types::{ProgramReach, TypedDefinition, TypedExprKind, TypedProgram};

pub struct ItemDescriptions<'d> {
    program: &'d TypedProgram,
    reach: &'d ProgramReach,
    definitions: &'d PlannedDefinitions<'d>,
    visibilities: ItemVisibilities,
}

impl<'d> ItemDescriptions<'d> {
    pub fn new(
        program: &'d TypedProgram,
        reach: &'d ProgramReach,
        definitions: &'d PlannedDefinitions<'d>,
    ) -> Self {
        let exports = (program.modules.iter()).flat_map(|module| module.exports.iter().copied());
        Self {
            program,
            reach,
            definitions,
            visibilities: ItemVisibilities::new(
                exports.collect(),
                reach.used_from_other_modules.clone(),
            ),
        }
    }

    pub fn describe(&self, binding: BindingId) -> ItemInfo {
        let (module, kind) = self.place_and_kind(binding);
        ItemInfo {
            module,
            name: self.rust_name(binding, kind),
            kind,
            visibility: self.visibilities.of(binding),
        }
    }

    fn place_and_kind(&self, binding: BindingId) -> (ModuleId, ItemKind) {
        match self.definitions.entry(binding) {
            Some(entry) => (entry.module, self.definition_kind(entry.definition)),
            None => (
                self.reach.type_modules[&binding],
                self.named_type_kind(binding),
            ),
        }
    }

    fn definition_kind(&self, definition: &TypedDefinition) -> ItemKind {
        match &definition.value.kind {
            TypedExprKind::Fn(_) => ItemKind::Function,
            _ if self.definitions.is_const_evaluable(&definition.value) => ItemKind::Const,
            _ => ItemKind::Static,
        }
    }

    fn named_type_kind(&self, binding: BindingId) -> ItemKind {
        match self.program.declarations.types().enums().get(binding) {
            Some(_) => ItemKind::Enum,
            None => ItemKind::Struct,
        }
    }

    fn rust_name(&self, binding: BindingId, kind: ItemKind) -> String {
        let name = self.program.bindings.get(binding).name();
        match kind {
            ItemKind::Function => self.function_name(binding, name),
            ItemKind::Const | ItemKind::Static => NameMangler::constant(name),
            ItemKind::Struct | ItemKind::Enum => NameMangler::type_name(name),
        }
    }

    fn function_name(&self, binding: BindingId, name: &str) -> String {
        let copies = self.program.ownership.field_copies.placed();
        (copies.rust_name(binding)).map_or_else(|| NameMangler::value(name), str::to_string)
    }
}
