use super::constructor::Constructor;
use super::constructor_tag::ConstructorTag;
use super::pattern_matrix::PatternMatrix;
use crate::core::{BindingId, PrimitiveType};
use crate::types::Type;
use crate::types::declarations::TypeDeclarations;
use crate::types::unification::ReferencePeeling;
use crate::types::variant_payloads::VariantPayloads;

pub(in crate::types) struct ConstructorCatalog<'a> {
    peeling: ReferencePeeling<'a>,
    types: &'a TypeDeclarations,
    payloads: VariantPayloads<'a>,
}

impl<'a> ConstructorCatalog<'a> {
    pub(in crate::types) fn new(
        peeling: ReferencePeeling<'a>,
        types: &'a TypeDeclarations,
        payloads: VariantPayloads<'a>,
    ) -> Self {
        Self {
            peeling,
            types,
            payloads,
        }
    }

    pub(in crate::types::patterns::coverage) fn constructors_named_by(
        &self,
        ty: &Type,
        matrix: &PatternMatrix,
    ) -> Option<Vec<Constructor>> {
        self.constructors(ty).filter(|constructors| {
            constructors
                .iter()
                .all(|constructor| matrix.heads_name(constructor.tag()))
        })
    }

    pub(in crate::types::patterns::coverage) fn constructors(
        &self,
        ty: &Type,
    ) -> Option<Vec<Constructor>> {
        match self.peeled(ty) {
            Type::Primitive(PrimitiveType::Bool) => Some(Self::booleans()),
            Type::Named(owner, arguments) => self.named_constructors(owner, &arguments),
            _ => None,
        }
    }

    pub(in crate::types::patterns::coverage) fn peeled(&self, ty: &Type) -> Type {
        self.peeling.peel(ty).0
    }

    fn booleans() -> Vec<Constructor> {
        [false, true]
            .into_iter()
            .map(|value| Constructor::new(ConstructorTag::Bool(value), Vec::new()))
            .collect()
    }

    fn named_constructors(&self, owner: BindingId, arguments: &[Type]) -> Option<Vec<Constructor>> {
        match self.payloads.variant_count(owner) {
            Some(count) => Some(self.variant_constructors(owner, count, arguments)),
            None => self
                .struct_constructor(owner, arguments)
                .map(|constructor| vec![constructor]),
        }
    }

    fn variant_constructors(
        &self,
        owner: BindingId,
        count: usize,
        arguments: &[Type],
    ) -> Vec<Constructor> {
        (0..count)
            .map(|index| {
                let stored = self
                    .types
                    .enums
                    .get(owner)
                    .and_then(|definition| definition.instantiated_payload(index, arguments))
                    .unwrap_or_default();
                let payload = self.payloads.seen_by_patterns(owner, index, stored);
                Constructor::new(ConstructorTag::Variant { owner, index }, payload)
            })
            .collect()
    }

    fn struct_constructor(&self, owner: BindingId, arguments: &[Type]) -> Option<Constructor> {
        let definition = self.types.structs.get(owner)?;
        let fields = definition
            .instantiated_fields(arguments)
            .into_iter()
            .map(|(_, field_type)| field_type)
            .collect();
        Some(Constructor::new(ConstructorTag::Struct(owner), fields))
    }
}

#[cfg(test)]
mod tests {
    use crate::types::patterns::coverage::SearchFixture;
    use crate::types::patterns::coverage::matrix::CoverPattern;

    #[test]
    fn a_column_whose_rows_name_every_constructor_is_split_by_all_of_them() {
        let fixture = SearchFixture::new();
        let arms = vec![
            SearchFixture::end(),
            SearchFixture::link(CoverPattern::wild(), CoverPattern::wild()),
        ];
        assert_eq!(
            fixture.constructors_named_by(arms, SearchFixture::chain_type()),
            Some(2)
        );
    }

    #[test]
    fn a_column_whose_rows_miss_a_constructor_is_not_split() {
        let fixture = SearchFixture::new();
        let arms = vec![SearchFixture::end()];
        assert_eq!(
            fixture.constructors_named_by(arms, SearchFixture::chain_type()),
            None
        );
    }
}
