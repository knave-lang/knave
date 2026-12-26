use super::declared_lifetimes::DeclaredLifetimes;
use crate::core::{BindingId, FieldLabel, FieldSpelling};
use crate::types::{EnumCases, EnumDefinition, GenericParam, StructDefinition, Type, TypedProgram};

#[derive(Clone, Copy)]
pub struct DeclaredPart<'p> {
    pub owner: BindingId,
    pub ty: &'p Type,
}

impl DeclaredPart<'_> {
    pub fn type_within(&self, owner: &Type, parameters: &[GenericParam]) -> Type {
        match owner {
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.type_within(inner, parameters),
            Type::Named(_, arguments) => {
                let replacements = parameters
                    .iter()
                    .map(|parameter| parameter.id)
                    .zip(arguments.iter().cloned())
                    .collect();
                self.ty.substitute(&replacements)
            }
            _ => self.ty.clone(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct DeclaredParts<'p> {
    program: &'p TypedProgram,
}

impl<'p> DeclaredParts<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn of_field(&self, owner: BindingId, field: &FieldLabel) -> Option<DeclaredPart<'p>> {
        let ty = match field.spelling {
            FieldSpelling::Pair(position) => self
                .enumeration(owner)?
                .payload_types()
                .nth(position.index())?,
            FieldSpelling::Bare | FieldSpelling::Keyword => {
                self.structure(owner)?.field(&field.name)?
            }
        };
        Some(DeclaredPart { owner, ty })
    }

    pub fn of_variant(&self, variant: BindingId) -> Vec<DeclaredPart<'p>> {
        let cases = EnumCases::new(self.program.declarations.types(), &self.program.bindings);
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

    pub fn lifetimes(&self, owner: BindingId) -> DeclaredLifetimes<'p> {
        let written = self
            .structure(owner)
            .map(|definition| definition.lifetimes.as_slice())
            .or_else(|| {
                self.enumeration(owner)
                    .map(|definition| definition.lifetimes.as_slice())
            });
        DeclaredLifetimes {
            written: written.unwrap_or_default(),
        }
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

#[cfg(test)]
mod tests {
    use super::DeclaredParts;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::types::Type;

    struct PartFixture;

    impl PartFixture {
        fn is_text_within(owner: &str) -> bool {
            let source = LambdaSource::new(&format!(
                r#"(use kernel new struct)
                (struct (boxed t) (value t))
                (defn main ()
                  (local text "a")
                  (local owner {owner})
                  (println 1))"#
            ));
            let owner = &source.bound("owner").ty;
            let Type::Named(named, _) = owner.innermost_referent() else {
                panic!("`{owner:?}` names no type");
            };
            let parts = DeclaredParts::new(source.program());
            let parameters = parts.type_parameters(*named).unwrap_or_default();
            let part = parts.of_owner(*named)[0];
            part.type_within(owner, parameters) == source.bound("text").ty
        }
    }

    #[test]
    fn a_part_of_a_generic_type_takes_the_arguments_of_its_owner() {
        assert!(PartFixture::is_text_within(r#"(new boxed (value "b"))"#));
    }

    #[test]
    fn a_part_behind_a_reference_takes_the_arguments_of_the_referent() {
        assert!(PartFixture::is_text_within(
            r#"(ref (new boxed (value "b")))"#
        ));
    }
}
