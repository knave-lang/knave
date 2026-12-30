use super::type_holes::TypeHoles;
use crate::core::{BindingId, FieldLabel};
use crate::types::declared_types::EnumCases;
use crate::types::ty::{GenericParam, Type};
use crate::types::typed::TypedProgram;

pub(super) struct ConstructedTypes<'p> {
    program: &'p TypedProgram,
}

impl<'p> ConstructedTypes<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn owner(&self, structure: BindingId, holes: &mut TypeHoles<'_>) -> Type {
        self.structure(structure, holes).0
    }

    pub(super) fn structure(
        &self,
        structure: BindingId,
        holes: &mut TypeHoles<'_>,
    ) -> (Type, Vec<Type>) {
        let structs = self.program.declarations.types().structs();
        let definition = (structs.get(structure)).expect("a typed struct form has a definition");
        let arguments = Self::holes_for(&definition.params, holes);
        let fields = (definition.instantiated_fields(&arguments).into_iter())
            .map(|(_, field)| field)
            .collect();
        (Type::Named(structure, arguments), fields)
    }

    pub(super) fn variant(
        &self,
        variant: BindingId,
        holes: &mut TypeHoles<'_>,
    ) -> (Type, Vec<Type>) {
        let types = self.program.declarations.types();
        let cases = EnumCases::new(types, &self.program.bindings);
        let owner = (cases.owner_of(variant)).expect("a typed variant names a variant binding");
        let definition = (cases.enumeration(owner)).expect("a typed variant's enum is declared");
        let arguments = Self::holes_for(&definition.params, holes);
        let payloads = cases.payload_of(variant, &arguments);
        (Type::Named(owner, arguments), payloads)
    }

    pub(super) fn field(
        &self,
        owner: &Type,
        label: &FieldLabel,
        holes: &TypeHoles<'_>,
    ) -> Option<Type> {
        let structs = self.program.declarations.types().structs();
        let owner = holes.beneath_borrows_and_boxes(owner);
        let owner = structs.behind(&owner)?;
        (owner.definition).instantiated_field(&label.name, owner.arguments)
    }

    fn holes_for(params: &[GenericParam], holes: &mut TypeHoles<'_>) -> Vec<Type> {
        params.iter().map(|_| holes.hole()).collect()
    }
}
