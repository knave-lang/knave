use crate::core::{BindingId, CoreModule};
use crate::diagnostic::Diagnostic;
use crate::types::RustType;
use crate::types::declarations::{
    CollectedEnum, CollectedImpl, CollectedRustTrait, CollectedStruct, CollectedTrait, DeclaredRow,
};
use crate::types::fields::DefiningModule;
use crate::types::prelude_maps::PreludeMaps;
use crate::types::traits::StructuralTrait;
use crate::types::written_bodies::WrittenBodies;

pub(in crate::types) trait DeclarationEntries {
    fn enter_struct(&mut self, binding: BindingId, collected: CollectedStruct);
    fn enter_private_struct(&mut self, binding: BindingId, module: DefiningModule);
    fn enter_enum(&mut self, binding: BindingId, collected: CollectedEnum);
    fn add_rust_type(&mut self, binding: BindingId, rust_type: RustType);
    fn record_maps(&mut self, maps: PreludeMaps);
    fn add_row(&mut self, row: DeclaredRow) -> Result<(), Diagnostic>;
    fn plan_boxes(&mut self);
    fn enter_trait(&mut self, collected: CollectedTrait);
    fn enter_rust_trait(&mut self, collected: CollectedRustTrait);
    fn enter_impl(&mut self, collected: CollectedImpl);
    fn add_structural_trait(&mut self, structural: StructuralTrait);
    fn enter_field_traits(&mut self, modules: &[CoreModule]);
    fn record_written_bodies(&mut self, written: WrittenBodies);
    fn freeze_declarations(&mut self);
}
