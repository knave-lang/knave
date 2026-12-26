use std::rc::Rc;

use crate::core::{BindingId, RustTraitDeclaration};
use crate::types::method_signature::MethodSignature;
use crate::types::{ProjectionTable, RustTrait, TraitMethodInfo};

pub(in crate::types) struct CollectedRustTrait<'a> {
    pub(in crate::types) declaration: &'a RustTraitDeclaration,
    pub(in crate::types) rust_trait: RustTrait,
    pub(in crate::types) methods: Vec<(BindingId, TraitMethodInfo)>,
}

impl<'a> CollectedRustTrait<'a> {
    pub(in crate::types) fn new(
        declaration: &'a RustTraitDeclaration,
        rust_trait: RustTrait,
        projections: &ProjectionTable,
    ) -> Self {
        let methods = declaration
            .methods
            .iter()
            .map(|method| {
                let signature = MethodSignature::new(&method.signature, declaration.self_variable);
                let info = TraitMethodInfo {
                    trait_binding: declaration.binding,
                    rust_name: Rc::clone(&declaration.path),
                    receiver: signature.receiver(),
                    self_place: signature.self_place(projections),
                };
                (method.binding, info)
            })
            .collect();
        Self {
            declaration,
            rust_trait,
            methods,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CollectedRustTrait;
    use crate::core::ReferenceKind;
    use crate::types::traits::TraitFixture;
    use crate::types::written_type_fixture::WrittenTypeFixture as Fixture;
    use crate::types::{ProjectionTable, ReceiverKind, RustTrait};

    #[test]
    fn a_rust_trait_enters_its_methods_as_synthetic_with_their_receivers() {
        let mut fixture = TraitFixture::new();
        let self_variable = fixture.types.type_variable("self");
        let receiver = Fixture::reference(
            ReferenceKind::Mutable,
            Fixture::named(self_variable, Vec::new()),
        );
        let method =
            fixture.trait_method(Fixture::function(vec![receiver], Fixture::integer()), None);
        let method_binding = method.binding;
        let mut declaration = fixture.rust_trait_declaration(vec![method]);
        declaration.self_variable = self_variable;
        let rust_trait = RustTrait::unreached(&declaration);
        let projections = ProjectionTable::default();
        let collected = CollectedRustTrait::new(&declaration, rust_trait, &projections);
        fixture.enter_rust_trait(collected);
        let checker = &fixture.types.checker;
        let info = checker.declarations.traits().methods.get(&method_binding);
        let info = info.expect("the method is entered");
        assert_eq!(info.trait_binding, declaration.binding);
        assert_eq!(info.receiver, Some(ReceiverKind::Mutable));
        assert!(
            checker
                .collected
                .synthetic_bindings
                .contains(&method_binding)
        );
        assert!(
            checker
                .declarations
                .traits()
                .table
                .get(declaration.binding)
                .is_some()
        );
    }
}
