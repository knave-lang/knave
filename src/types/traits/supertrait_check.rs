use crate::core::{BindingArena, BindingId};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::declarations::Declarations;
use crate::types::display::TypeDisplay;
use crate::types::problems::TypeProblems;
use crate::types::ty::{Bound, Type};
use crate::types::typed_trait_impl::TypedTraitImpl;
use crate::types::unifier::Unifier;

pub(in crate::types) struct SupertraitCheck<'c> {
    declarations: &'c Declarations,
    bindings: &'c BindingArena,
    unifier: &'c Unifier,
}

impl<'c> SupertraitCheck<'c> {
    pub(in crate::types) fn new(
        declarations: &'c Declarations,
        bindings: &'c BindingArena,
        unifier: &'c Unifier,
    ) -> Self {
        Self {
            declarations,
            bindings,
            unifier,
        }
    }

    pub(in crate::types) fn missing(&self, display: &TypeDisplay) -> Diagnostics {
        let implementations = self.declarations.traits().impls.iter();
        implementations
            .flat_map(|implementation| {
                let implementor = &implementation.implementor;
                let shown = display.show(implementor);
                (self.supertraits(implementation.trait_binding).into_iter())
                    .filter(|supertrait| !self.is_met(supertrait, implementor))
                    .map(move |supertrait| self.missing_one(implementation, &supertrait, &shown))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn supertraits(&self, trait_binding: BindingId) -> Vec<Bound> {
        let table = &self.declarations.traits().table;
        (table.get(trait_binding))
            .map(|rust_trait| rust_trait.rows().reached().supertraits().to_vec())
            .unwrap_or_default()
    }

    fn is_met(&self, supertrait: &Bound, implementor: &Type) -> bool {
        self.declarations
            .traits()
            .table
            .satisfies(
                supertrait,
                implementor,
                &|candidate, bound| match candidate {
                    Type::Generic(generic) => {
                        Some(self.unifier.generic_bounds(*generic).contains(bound))
                    }
                    _ => None,
                },
            )
    }

    fn missing_one(
        &self,
        implementation: &TypedTraitImpl,
        supertrait: &Bound,
        implementor: &str,
    ) -> Diagnostic {
        let table = &self.declarations.traits().table;
        let help = (table.get(supertrait.binding)).and_then(|known| known.help.clone());
        TypeProblems::missing_supertrait(
            self.bindings.get(implementation.trait_binding).name(),
            self.bindings.get(supertrait.binding).name(),
            implementor,
            implementation.implementor_span,
            help,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::SupertraitCheck;
    use crate::types::Implementor;
    use crate::types::declarations::{CollectedImpl, DeclarationsFixture};
    use crate::types::display::TypeDisplay;
    use crate::types::ty::{Bound, GenericId, Scheme, Type};
    use crate::types::typed_trait_impl::TypedTraitImpl;
    use crate::types::unifier::Unifier;

    const SOURCE: &str = "
        (trait (duplicable (clone))
          (duplicate-first (fn ((ref self)) bool)))
        (impl duplicable i64
          (duplicate-first (number) true))
        (type keeps (fn ((vec i64)) bool))
        (defn keeps (items) true)
        (defn main () (do))";

    struct SupertraitFixture {
        declarations: DeclarationsFixture,
        unifier: Unifier,
        generic: GenericId,
    }

    impl SupertraitFixture {
        fn new() -> Self {
            let mut fixture = Self {
                declarations: DeclarationsFixture::new(SOURCE),
                unifier: Unifier::default(),
                generic: GenericId::new(0),
            };
            fixture.enter_impl_for_a_generic_vector();
            fixture
        }

        fn enter_impl_for_a_generic_vector(&mut self) {
            let Type::Named(vector, _) = self.declarations.parameter("keeps") else {
                panic!("the parameter is a vector");
            };
            let implementor = Type::Named(vector, vec![Type::Generic(self.generic)]);
            let written = &self.declarations.traits().impls[0];
            let definition = TypedTraitImpl {
                trait_binding: written.trait_binding,
                implementor: implementor.clone(),
                params: Vec::new(),
                associated: Vec::new(),
                implementor_span: written.implementor_span,
                module: written.module,
                methods: Vec::new(),
            };
            let row = Implementor {
                scheme: Scheme::monomorphic(implementor),
                argument: None,
            };
            self.declarations
                .enter_impl(CollectedImpl::new(row, definition));
        }

        fn bound_generic_by_clone(&mut self) {
            let clone = Bound::plain(self.declarations.trait_named("clone"));
            self.unifier.register_generic(self.generic, vec![clone]);
        }

        fn missing_count(&self) -> usize {
            let declarations = self.declarations.declarations();
            let bindings = self.declarations.program_bindings();
            let display = TypeDisplay::new(bindings, self.declarations.generics());
            SupertraitCheck::new(declarations, bindings, &self.unifier)
                .missing(&display)
                .len()
        }
    }

    #[test]
    fn a_generic_impl_meets_a_supertrait_through_its_generic_bound() {
        let mut fixture = SupertraitFixture::new();
        fixture.bound_generic_by_clone();
        assert_eq!(fixture.missing_count(), 0);
    }

    #[test]
    fn a_generic_impl_without_the_generic_bound_misses_the_supertrait() {
        let fixture = SupertraitFixture::new();
        assert_eq!(fixture.missing_count(), 1);
    }
}
