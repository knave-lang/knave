use rustc_hash::FxHashSet;

use crate::core::{BindingId, CoreModule, Item, ItemKind};
use crate::modules::ModuleSources;
use crate::types::ty::Type;

#[derive(Default)]
pub(in crate::types) struct ProgramRustTypes {
    declared: FxHashSet<BindingId>,
}

impl ProgramRustTypes {
    pub(in crate::types) fn record(&mut self, modules: &[CoreModule]) {
        self.declared = modules
            .iter()
            .filter(|module| !ModuleSources::is_prelude(&module.path))
            .flat_map(|module| &module.items)
            .filter_map(Self::declared_rust_type)
            .collect();
    }

    fn declared_rust_type(item: &Item) -> Option<BindingId> {
        match &item.kind {
            ItemKind::RustType(declaration) => Some(declaration.binding),
            ItemKind::Enum(binding, _, _, Some(_), _) => Some(*binding),
            _ => None,
        }
    }

    pub(in crate::types) fn occur_in(&self, ty: &Type) -> bool {
        matches!(ty, Type::Named(binding, _) if self.declared.contains(binding))
            || ty.parts().into_iter().any(|part| self.occur_in(part))
    }
}

#[cfg(test)]
mod tests {
    use super::ProgramRustTypes;
    use crate::typed_fixtures::TypedSource;
    use crate::types::ty::Type;

    struct DeclaredTypesFixture {
        source: TypedSource,
        rust_types: ProgramRustTypes,
    }

    impl DeclaredTypesFixture {
        const PROGRAM: &str = "
            (deftype (shared item) (rust \"std::rc::Rc<{0}>\"))
            (defenum (lent item) (rust \"std::borrow::Cow\") (owned item))
            (defenum (choice item) (chosen item))
            (defn main ())";

        fn new() -> Self {
            let source = TypedSource::expand(Self::PROGRAM);
            let mut rust_types = ProgramRustTypes::default();
            rust_types.record(&source.program().modules);
            Self { source, rust_types }
        }

        fn holds(&self, name: &str) -> bool {
            self.rust_types.occur_in(&self.named(name))
        }

        fn named(&self, name: &str) -> Type {
            Type::Named(self.source.binding_named(name), vec![Type::bool()])
        }
    }

    #[test]
    fn a_rust_type_and_a_rust_enum_of_the_program_occur() {
        let fixture = DeclaredTypesFixture::new();
        assert!(fixture.holds("shared"));
        assert!(fixture.holds("lent"));
    }

    #[test]
    fn a_rust_type_occurs_inside_another_type() {
        let fixture = DeclaredTypesFixture::new();
        let borrowed = Type::shared(fixture.named("shared"));
        assert!(fixture.rust_types.occur_in(&borrowed));
    }

    #[test]
    fn an_enum_that_the_program_defines_does_not_occur() {
        assert!(!DeclaredTypesFixture::new().holds("choice"));
    }

    #[test]
    fn a_rust_type_of_the_prelude_does_not_occur() {
        assert!(!DeclaredTypesFixture::new().holds("vec"));
    }
}
