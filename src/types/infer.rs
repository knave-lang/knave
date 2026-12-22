mod argument_list_capabilities;
mod box_coercion;
mod callee_functions;
mod closure_capabilities;
mod field_capabilities;
mod form_capabilities;
mod function_value_capabilities;
mod iteration_capabilities;
mod map_key_capabilities;
mod match_capabilities;
mod open_write_capabilities;
mod passing_capabilities;
mod struct_capabilities;
mod try_capabilities;
mod variant_site_capabilities;

use rustc_hash::FxHashMap;

use super::checker::TypeChecker;
use super::pending::DecidedBorrows;
use super::problems::TypeProblems;
use super::ty::{Scheme, Type};
use super::typed::{Borrow, TypedExpr};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;

impl TypeChecker {
    pub(super) fn global_type(&mut self, binding: BindingId) -> Type {
        if let Some(current) = self.component.get(&binding) {
            return current.clone();
        }
        match self.schemes.get(&binding).cloned() {
            Some(scheme) => {
                let called = self.called_scheme(binding, scheme);
                self.instantiation().instantiate(&called)
            }
            None => {
                assert!(
                    !self.outcomes.is_unreached(binding),
                    "the definition graph missed a reference to the prelude's `{}`",
                    self.bindings.get(binding).name()
                );
                self.unifier.fresh()
            }
        }
    }

    fn called_scheme(&self, binding: BindingId, scheme: Scheme) -> Scheme {
        let fields = (self.declarations.traits().rust_paths()).field_traits();
        (self.collected.copies).called_scheme(
            (binding, scheme),
            &self.recursive_group,
            fields.bindings(),
        )
    }

    pub(super) fn decide_pending_borrows(&mut self) -> DecidedBorrows {
        let pending = std::mem::take(&mut self.deferred.borrows);
        let mut decided = FxHashMap::default();
        for (id, pending) in pending.iter().enumerate() {
            let decision = self.argument_passing().decide(pending);
            let borrow = decision.unwrap_or_else(|diagnostic| {
                self.diagnostics.push(diagnostic);
                Borrow::None
            });
            decided.insert(id, borrow);
        }
        DecidedBorrows::new(decided)
    }

    fn point_struct_base_to_fields(&self, error: Diagnostic, base: &Type) -> Diagnostic {
        if self.is_struct_type(base) {
            error.with_help(TypeProblems::struct_base_help())
        } else {
            error
        }
    }

    fn is_struct_type(&self, ty: &Type) -> bool {
        let declared = self.declared_types();
        matches!(self.unifier.shallow(ty), Type::Named(binding, _) if declared.is_struct(binding))
    }

    fn moved_field_base(&mut self, base: TypedExpr) -> TypedExpr {
        if self.reads_owned_field(&base) {
            TypedExpr {
                ty: self.place_types().moved(&base, &self.copy_rules()),
                ..base
            }
        } else {
            base
        }
    }

    fn reads_owned_field(&self, base: &TypedExpr) -> bool {
        base.field_place().is_some_and(|place| {
            place.reads_field()
                && !matches!(
                    self.unifier.shallow(place.root_type),
                    Type::Ref(..) | Type::Mut(..)
                )
        })
    }

    fn fresh_arguments(&mut self, binding: BindingId) -> Vec<Type> {
        (self.collected.type_arities).fresh_arguments(binding, &mut self.unifier)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use rustc_hash::FxHashSet;

    use super::TypeChecker;
    use crate::core::{BindingArena, BindingInfo, BindingKind, ModuleId};
    use crate::source::{SourceId, Span};
    use crate::types::Type;
    use crate::types::definition_outcomes::DefinitionOutcomes;
    use crate::types::forms::{ExpressionForm, VariableReference};

    struct PlaceTypeFixture {
        checker: TypeChecker,
        span: Span,
    }

    impl PlaceTypeFixture {
        fn new() -> Self {
            Self {
                checker: TypeChecker::new::<crate::types::DroppedInlineSchemes>(
                    BindingArena::default(),
                ),
                span: Span::new(SourceId::new(0), 0..0),
            }
        }

        fn global_without_a_scheme(&mut self) -> Type {
            let binding = self.checker.bindings.add(BindingInfo::new(
                "missing".into(),
                BindingKind::Global(ModuleId::new(0)),
                None,
            ));
            self.checker.global_type(binding)
        }

        fn type_of_an_unreached_prelude_definition(&mut self) -> Type {
            let binding = self.checker.bindings.add(BindingInfo::new(
                "missed".into(),
                BindingKind::Global(ModuleId::new(0)),
                None,
            ));
            self.checker.outcomes =
                DefinitionOutcomes::new(Rc::new(FxHashSet::from_iter([binding])));
            self.checker.global_type(binding)
        }

        fn rejects_a_compile_time_only_global(&mut self) -> bool {
            let binding = self.checker.bindings.add(BindingInfo::new(
                "hidden".into(),
                BindingKind::Global(ModuleId::new(0)),
                None,
            ));
            self.checker.unchecked.insert(binding);
            VariableReference::new(binding, self.span)
                .type_against(&mut self.checker, None)
                .is_err()
        }
    }

    #[test]
    fn a_global_without_a_scheme_gets_a_fresh_type() {
        let mut fixture = PlaceTypeFixture::new();
        assert!(matches!(fixture.global_without_a_scheme(), Type::Var(_)));
    }

    #[test]
    #[should_panic(expected = "the definition graph missed a reference")]
    fn a_reference_to_an_unreached_prelude_definition_panics() {
        PlaceTypeFixture::new().type_of_an_unreached_prelude_definition();
    }

    #[test]
    fn a_compile_time_only_global_is_rejected() {
        let mut fixture = PlaceTypeFixture::new();
        assert!(fixture.rejects_a_compile_time_only_global());
    }
}
