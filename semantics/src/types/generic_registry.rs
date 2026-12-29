mod associated_type_names;
mod generic_origins;
mod literal_origin;

use rustc_hash::FxHashMap;

use super::declarations::DeclaredGenerics;
use super::ty::{Bound, GenericId, GenericParam};

pub use associated_type_names::AssociatedTypeNames;
pub use generic_origins::GenericOrigins;
pub use literal_origin::LiteralOrigin;

#[derive(Default)]
pub(super) struct GenericRegistry {
    params: FxHashMap<GenericId, GenericParam>,
    origins: GenericOrigins,
    associated_types: AssociatedTypeNames,
}

impl GenericRegistry {
    pub(super) fn declare(&mut self, name: &str, bounds: Vec<Bound>) -> GenericParam {
        let param = GenericParam {
            id: GenericId::new(self.params.len()),
            name: name.into(),
            bounds,
        };
        self.replace(&param);
        param
    }

    pub(super) fn replace(&mut self, param: &GenericParam) {
        self.params.insert(param.id, param.clone());
    }

    pub(super) fn param(&self, generic: GenericId) -> Option<&GenericParam> {
        self.params.get(&generic)
    }

    pub(super) fn params(&self) -> &FxHashMap<GenericId, GenericParam> {
        &self.params
    }

    pub(super) fn origins(&self) -> &GenericOrigins {
        &self.origins
    }

    pub(super) fn origins_mut(&mut self) -> &mut GenericOrigins {
        &mut self.origins
    }

    pub(super) fn associated_types_mut(&mut self) -> &mut AssociatedTypeNames {
        &mut self.associated_types
    }
}

impl From<GenericRegistry> for DeclaredGenerics {
    fn from(registry: GenericRegistry) -> Self {
        Self {
            params: registry.params,
            origins: registry.origins.with_disputed_as_type_parameters(),
            associated_types: registry.associated_types,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GenericRegistry, LiteralOrigin};
    use crate::core::BindingId;
    use crate::types::declarations::DeclaredGenerics;
    use crate::types::ty::{Bound, GenericId};
    use crate::types::unifier::LiteralKind;

    struct RegistryFixture {
        registry: GenericRegistry,
    }

    impl RegistryFixture {
        const DISPLAY: BindingId = BindingId::from_index(0);

        fn new() -> Self {
            Self {
                registry: GenericRegistry::default(),
            }
        }

        fn declared(&mut self, name: &str) -> GenericId {
            self.registry.declare(name, Vec::new()).id
        }
    }

    #[test]
    fn each_declared_generic_gets_the_next_id() {
        let mut fixture = RegistryFixture::new();
        assert_eq!(fixture.declared("a"), GenericId::new(0));
        assert_eq!(fixture.declared("b"), GenericId::new(1));
    }

    #[test]
    fn a_declared_generic_is_found_by_its_id() {
        let mut fixture = RegistryFixture::new();
        let generic = fixture.declared("a");
        let param = fixture.registry.param(generic).expect("a is declared");
        assert_eq!(&*param.name, "a");
        assert!(fixture.registry.params().contains_key(&generic));
    }

    #[test]
    fn a_replaced_generic_keeps_its_new_bounds() {
        let mut fixture = RegistryFixture::new();
        let mut param = fixture.registry.declare("a", Vec::new());
        param.bounds = vec![Bound::plain(RegistryFixture::DISPLAY)];
        fixture.registry.replace(&param);
        let replaced = fixture.registry.param(param.id).expect("a is declared");
        assert_eq!(replaced.bounds, param.bounds);
    }

    #[test]
    fn the_declared_generics_keep_each_parameter_and_its_origin() {
        let mut fixture = RegistryFixture::new();
        let generic = fixture.declared("item");
        (fixture.registry.origins_mut())
            .mark_literal(generic, LiteralOrigin::Open(LiteralKind::Integer));
        let declared = DeclaredGenerics::from(fixture.registry);
        assert_eq!(
            declared.origins.literal(generic),
            Some(LiteralKind::Integer)
        );
        assert!(declared.params.contains_key(&generic));
    }
}
