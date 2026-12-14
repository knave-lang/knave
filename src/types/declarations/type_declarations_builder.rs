use super::DeclaredRow;
use super::collected_enum::CollectedEnum;
use super::collected_struct::CollectedStruct;
use super::type_declarations::TypeDeclarations;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::RustType;
use crate::types::boxes::BoxPlanner;
use crate::types::prelude_maps::PreludeMaps;

pub(in crate::types) struct TypeDeclarationsBuilder<'a> {
    types: &'a mut TypeDeclarations,
}

impl<'a> TypeDeclarationsBuilder<'a> {
    pub(in crate::types) fn new(types: &'a mut TypeDeclarations) -> Self {
        Self { types }
    }

    pub(in crate::types) fn enter_struct(
        self,
        binding: BindingId,
        collected: CollectedStruct,
        diagnostics: &mut Diagnostics,
    ) {
        self.types.structs.add(binding, collected.definition);
        diagnostics.extend(collected.problem.into_iter().collect());
    }

    pub(in crate::types) fn enter_enum(
        self,
        binding: BindingId,
        collected: CollectedEnum,
        diagnostics: &mut Diagnostics,
    ) {
        if let Some(rust_type) = collected.rust_type {
            self.types.rust_types.add(binding, rust_type);
        }
        self.types.enums.add(binding, collected.definition);
        diagnostics.extend(collected.problems.into_iter().collect());
    }

    pub(in crate::types) fn add_rust_type(self, binding: BindingId, rust_type: RustType) {
        self.types.rust_types.add(binding, rust_type);
    }

    pub(in crate::types) fn record_maps(self, maps: PreludeMaps) {
        self.types.rust_types.record_maps(maps);
    }

    pub(in crate::types) fn add_row(self, row: DeclaredRow) -> Result<(), Diagnostic> {
        match row {
            DeclaredRow::MismatchHelp(row) => self.types.mismatch_helps.add(row),
            DeclaredRow::TextView(row) => self.types.text_views.add(row),
        }
    }

    pub(in crate::types) fn plan_boxes(self) {
        let types = self.types;
        types.box_binding = types.rust_types.box_binding();
        if let Some(box_binding) = types.box_binding {
            types.inferred_boxes =
                BoxPlanner::add_boxes(&mut types.structs, &mut types.enums, box_binding);
        }
    }
}
