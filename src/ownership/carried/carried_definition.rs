use super::carried_reach::CarriedReach;
use super::carried_sources::CarriedSources;
use super::carried_type::{CarriedParts, CarriedType};
use super::declared_sources::DeclaredSources;
use crate::core::{BindingId, BindingKind, VariantInfo};
use crate::types::owners::IteratorDrop;
use crate::types::{GenericParam, Lifetime, Type, TypedProgram};

pub struct CarriedDefinition<'p> {
    program: &'p TypedProgram,
    binding: BindingId,
    lifetimes: &'p [BindingId],
    params: &'p [GenericParam],
    fields: Vec<&'p Type>,
}

impl<'p> CarriedDefinition<'p> {
    pub fn of_struct(program: &'p TypedProgram, binding: BindingId) -> Option<Self> {
        let definition = program.declarations.types().structs().get(binding)?;
        Some(Self {
            program,
            binding,
            lifetimes: &definition.lifetimes,
            params: &definition.params,
            fields: definition.fields.iter().map(|(_, field)| field).collect(),
        })
    }

    pub fn of_variant(program: &'p TypedProgram, variant: BindingId) -> Option<Self> {
        match program.bindings.get(variant).kind() {
            BindingKind::Variant(_, VariantInfo { owner, index, .. }) => {
                Self::of_case(program, owner, index)
            }
            _ => None,
        }
    }

    pub fn of_case(program: &'p TypedProgram, binding: BindingId, index: usize) -> Option<Self> {
        let definition = program.declarations.types().enums().get(binding)?;
        Some(Self {
            program,
            binding,
            lifetimes: &definition.lifetimes,
            params: &definition.params,
            fields: definition.variants.get(index)?.payload_types(),
        })
    }

    pub fn holding(&self, field: usize, carried: &CarriedType) -> CarriedType {
        let sources = DeclaredSources::of(self.program, self.fields[field], carried);
        CarriedParts {
            binding: self.binding,
            arguments: (self.params.iter())
                .map(|parameter| sources.generic(parameter.id))
                .collect(),
            lifetimes: sources.lifetimes,
            iterators: IteratorDrop::Plain,
        }
        .carried()
    }

    pub fn fields_of(&self, carried: &CarriedType) -> Vec<CarriedType> {
        let sources = self.sources_in(carried);
        if sources.is_empty() {
            return vec![CarriedType::Free; self.fields.len()];
        }
        let reach = CarriedReach::of(self.program, sources);
        self.fields
            .iter()
            .map(|field| reach.carried_by(field))
            .collect()
    }

    fn sources_in(&self, carried: &CarriedType) -> CarriedSources {
        let mut sources = CarriedSources::default();
        match carried.parts_of(self.binding) {
            Some(parts) => {
                sources.lifetimes.extend(parts.lifetimes.iter().copied());
                (self.params.iter().zip(&parts.arguments))
                    .for_each(|(parameter, part)| sources.add_generic(parameter.id, part));
            }
            None if carried.is_free() => {}
            None => {
                sources.lifetimes.insert(Lifetime::Elided);
                (self.params.iter())
                    .for_each(|parameter| sources.add_generic(parameter.id, &CarriedType::Whole));
            }
        }
        if sources.lifetimes.contains(&Lifetime::Elided) {
            sources
                .lifetimes
                .extend(self.lifetimes.iter().copied().map(Lifetime::Written));
        }
        sources
    }
}

#[cfg(test)]
mod tests {
    use super::{CarriedDefinition, CarriedType};
    use crate::core::BindingId;
    use crate::types::TypedProgramFixture;

    struct DefinitionFixture {
        typed: TypedProgramFixture,
    }

    impl DefinitionFixture {
        const SOURCE: &'static str = "
            (defstruct label :text (ref str) :size int)
            (defstruct (written 'a 'b) :one (ref 'a str) :two (ref 'b str))
            (defstruct (open a b) :one a :two b)
            (defstruct (mixed a) :one a :two (ref str))
            (defn main ())";

        fn new() -> Self {
            Self {
                typed: TypedProgramFixture::new(Self::SOURCE),
            }
        }

        fn definition(&self, name: &str) -> CarriedDefinition<'_> {
            let program = self.typed.program();
            let binding = (0..)
                .map(BindingId::from_index)
                .filter(|binding| program.bindings.get(*binding).name() == name)
                .find(|binding| (program.declarations.types().structs().get(*binding)).is_some())
                .expect("the source declares the struct");
            CarriedDefinition::of_struct(program, binding).expect("the binding is a struct")
        }
    }

    #[test]
    fn a_value_that_carries_nothing_has_free_fields() {
        let fixture = DefinitionFixture::new();
        let fields = fixture.definition("label").fields_of(&CarriedType::Free);
        assert_eq!(fields, [CarriedType::Free, CarriedType::Free]);
    }

    #[test]
    fn a_value_of_unknown_parts_carries_in_every_field_that_borrows() {
        let fixture = DefinitionFixture::new();
        let borrow = CarriedType::Free.borrowed();
        let hidden = fixture.definition("label").fields_of(&CarriedType::Whole);
        assert_eq!(hidden, [borrow.clone(), CarriedType::Free]);
        let written = fixture.definition("written").fields_of(&CarriedType::Whole);
        assert_eq!(written, [borrow.clone(), borrow]);
        let open = fixture.definition("open").fields_of(&CarriedType::Whole);
        assert_eq!(open, [CarriedType::Whole, CarriedType::Whole]);
    }

    #[test]
    fn a_built_value_gives_back_the_field_that_it_holds() {
        let fixture = DefinitionFixture::new();
        let open = fixture.definition("open");
        let borrow = CarriedType::Free.borrowed();
        let held = open.holding(1, &borrow);
        assert_eq!(open.fields_of(&held), [CarriedType::Free, borrow]);
    }

    #[test]
    fn a_borrow_in_a_generic_field_stays_out_of_a_field_with_an_unwritten_lifetime() {
        let fixture = DefinitionFixture::new();
        let mixed = fixture.definition("mixed");
        let borrow = CarriedType::Free.borrowed();
        let generic = mixed.holding(0, &borrow);
        assert_eq!(
            mixed.fields_of(&generic),
            [borrow.clone(), CarriedType::Free]
        );
        let unwritten = mixed.holding(1, &borrow);
        assert_eq!(mixed.fields_of(&unwritten), [CarriedType::Free, borrow]);
    }
}
