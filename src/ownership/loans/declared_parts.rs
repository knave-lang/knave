use crate::core::BindingId;
use crate::types::{
    EnumCases, EnumDefinition, GenericParam, Lifetime, StructDefinition, Type, TypedProgram,
};

#[derive(Clone, Copy)]
pub struct DeclaredPart<'p> {
    pub owner: BindingId,
    pub ty: &'p Type,
}

#[derive(Clone, Copy)]
pub struct DeclaredParts<'p> {
    program: &'p TypedProgram,
}

impl<'p> DeclaredParts<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn of_field(&self, owner: BindingId, field: &str) -> Option<DeclaredPart<'p>> {
        let ty = self.structure(owner)?.field(field)?;
        Some(DeclaredPart { owner, ty })
    }

    pub fn of_variant(&self, variant: BindingId) -> Vec<DeclaredPart<'p>> {
        let cases = EnumCases::new(self.program);
        let Some(owner) = cases.owner_of(variant) else {
            return Vec::new();
        };
        cases
            .case(variant)
            .into_iter()
            .flat_map(|(_, case)| case.payload_types())
            .map(|ty| DeclaredPart { owner, ty })
            .collect()
    }

    pub fn of_owner(&self, owner: BindingId) -> Vec<DeclaredPart<'p>> {
        let payloads = self
            .enumeration(owner)
            .into_iter()
            .flat_map(EnumDefinition::payload_types)
            .map(|ty| DeclaredPart { owner, ty });
        self.of_structure(owner)
            .into_iter()
            .chain(payloads)
            .collect()
    }

    fn of_structure(&self, owner: BindingId) -> Vec<DeclaredPart<'p>> {
        self.structure(owner)
            .into_iter()
            .flat_map(|definition| &definition.fields)
            .map(|(_, ty)| DeclaredPart { owner, ty })
            .collect()
    }

    pub fn elided_lifetime(&self, owner: BindingId) -> Lifetime {
        let written = self
            .structure(owner)
            .map(|definition| &definition.lifetimes)
            .or_else(|| {
                self.enumeration(owner)
                    .map(|definition| &definition.lifetimes)
            });
        written
            .and_then(|lifetimes| lifetimes.first())
            .map_or(Lifetime::Elided, |first| Lifetime::written(*first))
    }

    pub fn type_parameters(&self, owner: BindingId) -> Option<&'p [GenericParam]> {
        self.structure(owner)
            .map(|definition| definition.params.as_slice())
            .or_else(|| {
                self.enumeration(owner)
                    .map(|definition| definition.params.as_slice())
            })
    }

    pub fn hides_a_lifetime(&self, named: BindingId) -> bool {
        self.type_parameters(named).is_some() && self.program.definition_holds_borrow(named)
    }

    fn structure(&self, owner: BindingId) -> Option<&'p StructDefinition> {
        self.program.declarations.types().structs().get(owner)
    }

    fn enumeration(&self, owner: BindingId) -> Option<&'p EnumDefinition> {
        self.program.declarations.types().enums().get(owner)
    }
}
