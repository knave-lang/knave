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
use super::ty::Type;
use super::typed::{Borrow, TypedExpr};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;

impl TypeChecker {
    pub(super) fn decide_pending_borrows(&mut self) -> DecidedBorrows {
        let pending = std::mem::take(&mut self.deferred.borrows.of_arguments);
        let mut decided = FxHashMap::default();
        for (id, pending) in pending.iter().enumerate() {
            let decision = self.argument_passing().decide(pending);
            let borrow = decision.unwrap_or_else(|diagnostic| {
                self.reports.diagnostics.push(diagnostic);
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
    use rustc_hash::FxHashSet;

    use super::TypeChecker;
    use crate::core::{
        BindingArena, BindingInfo, BindingKind, Expr, ExprKind, Leaf, Literal, ModuleId,
    };
    use crate::source::{SourceId, Span};
    use crate::types::definition_order::DefinitionOrder;
    use crate::types::expectation::Expectation;
    use crate::types::forms::{
        ExpressionForm, GuidedChildTyping, PlaceReads, TypeCoercions, VariableReference,
    };
    use crate::types::ty::Type;
    use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};
    use crate::types::written_type_fixture::WrittenTypeFixture;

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

        fn rejects_a_compile_time_only_global(&mut self) -> bool {
            let binding = self.checker.bindings.add(BindingInfo::new(
                "hidden".into(),
                BindingKind::Global(ModuleId::new(0)),
                None,
            ));
            self.checker.schemes.order =
                DefinitionOrder::new(FxHashSet::from_iter([binding]), None);
            VariableReference::new(binding, self.span)
                .type_against(&mut self.checker, None)
                .is_err()
        }
    }

    #[test]
    fn a_compile_time_only_global_is_rejected() {
        let mut fixture = PlaceTypeFixture::new();
        assert!(fixture.rejects_a_compile_time_only_global());
    }

    struct CapabilityFixture;

    impl CapabilityFixture {
        fn leaf(leaf: TypedLeaf) -> TypedExpr {
            TypedExpr {
                kind: TypedExprKind::Leaf(leaf),
                ty: Type::unit(),
                span: WrittenTypeFixture::span(),
            }
        }
    }

    #[test]
    fn an_expression_typed_against_a_guide_counts_as_inferred() {
        let mut checker = WrittenTypeFixture::new().checker;
        let literal = ExprKind::Leaf(Leaf::Literal(Literal::Bool(true)));
        let child = Expr::new(literal, WrittenTypeFixture::span());
        let guide = Type::bool();
        let typed = checker.type_child_guided_by(&child, &Expectation::plain(&guide));
        assert!(typed.is_ok());
        assert_eq!(checker.records.checking.inferred_expressions, 1);
    }

    #[test]
    fn a_call_to_a_field_reader_is_a_field_place() {
        let mut fixture = WrittenTypeFixture::new();
        let reader = fixture.type_variable("name-reader");
        let person = fixture.type_variable("person");
        let readers = &mut fixture.checker.collected.single_field_readers;
        readers.insert(reader, "name".into());
        let argument = TypedArgument {
            value: CapabilityFixture::leaf(TypedLeaf::Local(person)),
            borrow: Borrow::None,
        };
        let callee = Box::new(CapabilityFixture::leaf(TypedLeaf::Global(reader)));
        let read = TypedExpr {
            kind: TypedExprKind::Call(callee, vec![argument]),
            ..CapabilityFixture::leaf(TypedLeaf::Local(person))
        };
        let place = fixture.checker.field_place(&read);
        assert_eq!(place.as_deref(), Some("(:name person)"));
    }

    #[test]
    fn a_mutable_borrow_coerces_to_a_shared_one() {
        let shared = Type::shared(Type::bool());
        let mutable = Type::mutable(Type::bool());
        let mut checker = WrittenTypeFixture::new().checker;
        assert!(checker.coerces(&shared, &mutable, WrittenTypeFixture::span()));
    }
}
