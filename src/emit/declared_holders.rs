use super::closure_hold::ClosureHold;
use super::held_closures::HeldClosures;
use crate::core::{BindingId, BindingKind, FieldLabel, FieldSpelling};
use crate::types::{EnumDefinition, GenericParam, StructDefinition, Type, TypedProgram};

pub(super) struct DeclaredHolders<'a> {
    program: &'a TypedProgram,
}

impl<'a> DeclaredHolders<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn payload_of(&self, variant: BindingId, held: &HeldClosures) -> Vec<Type> {
        let (_, definition, index) = self.enum_case(variant);
        definition
            .instantiated_payload(index, Self::arguments(held))
            .unwrap_or_default()
    }

    pub(super) fn fields_of(&self, owner: BindingId, held: &HeldClosures) -> Vec<Type> {
        (self
            .structure(owner)
            .instantiated_fields(Self::arguments(held)))
        .into_iter()
        .map(|(_, field)| field)
        .collect()
    }

    pub(super) fn field_of(&self, label: &FieldLabel, held: &HeldClosures) -> Option<Type> {
        match (label.spelling, held.marked().referent()) {
            (FieldSpelling::Pair(position), Type::Named(_, parts)) => {
                position.part_of(parts).cloned()
            }
            (_, Type::Named(owner, parts)) => (self.program.declarations.types().structs())
                .get(*owner)?
                .instantiated_field(&label.name, parts),
            _ => None,
        }
    }

    pub(super) fn variant(&self, variant: BindingId) -> (HeldClosures, Vec<&'a Type>) {
        let (owner, definition, index) = self.enum_case(variant);
        let payload = definition.variants[index].payload_types();
        (Self::generic(owner, &definition.params), payload)
    }

    pub(super) fn structure(&self, owner: BindingId) -> &'a StructDefinition {
        (self.program.declarations.types().structs().get(owner))
            .expect("a typed struct form names a struct")
    }

    pub(super) fn generic(owner: BindingId, params: &[GenericParam]) -> HeldClosures {
        let arguments = params.iter().map(|param| Type::Generic(param.id)).collect();
        HeldClosures::all(&Type::Named(owner, arguments), ClosureHold::Unknown)
    }

    fn enum_case(&self, variant: BindingId) -> (BindingId, &'a EnumDefinition, usize) {
        let BindingKind::Variant(_, info) = self.program.bindings.get(variant).kind() else {
            unreachable!("a typed variant form names a variant binding");
        };
        let definition = (self.program.declarations.types().enums().get(info.owner))
            .expect("a reached enum has a definition");
        (info.owner, definition, info.index)
    }

    fn arguments(held: &HeldClosures) -> &[Type] {
        match held.marked().referent() {
            Type::Named(_, arguments) => arguments,
            _ => &[],
        }
    }
}
