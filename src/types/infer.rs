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
mod template_capabilities;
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
        BindingArena, BindingId, BindingInfo, BindingKind, Expr, ExprKind, Leaf, Literal, ModuleId,
    };
    use crate::source::{SourceId, Span};
    use crate::types::DroppedInlineSchemes;
    use crate::types::definition_order::DefinitionOrder;
    use crate::types::expectation::Expectation;
    use crate::types::forms::{
        ExpressionForm, GuidedChildTyping, PlaceReads, TypeCoercions, VariableReference,
    };
    use crate::types::ty::Type;
    use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

    struct EmptyCheckerFixture {
        checker: TypeChecker,
    }

    impl EmptyCheckerFixture {
        fn new() -> Self {
            Self {
                checker: TypeChecker::new::<DroppedInlineSchemes>(BindingArena::default()),
            }
        }

        fn rejects_a_compile_time_only_global(&mut self) -> bool {
            let binding = self.global("hidden");
            self.checker.schemes.order =
                DefinitionOrder::new(FxHashSet::from_iter([binding]), None);
            VariableReference::new(binding, Self::span())
                .type_against(&mut self.checker, None)
                .is_err()
        }

        fn field_reader_call(&mut self, label: &str, local: &str) -> TypedExpr {
            let reader = self.field_reader(label);
            let argument = TypedArgument {
                value: Self::leaf(TypedLeaf::Local(self.binding(local, BindingKind::Local))),
                borrow: Borrow::None,
            };
            let callee = Box::new(Self::leaf(TypedLeaf::Global(reader)));
            Self::unit_expression(TypedExprKind::Call(callee, vec![argument]))
        }

        fn field_reader(&mut self, label: &str) -> BindingId {
            let reader = self.global("field-reader");
            let readers = &mut self.checker.collected.single_field_readers;
            readers.insert(reader, label.into());
            reader
        }

        fn global(&mut self, name: &str) -> BindingId {
            self.binding(name, BindingKind::Global(ModuleId::new(0)))
        }

        fn binding(&mut self, name: &str, kind: BindingKind) -> BindingId {
            let info = BindingInfo::new(name.into(), kind, None);
            self.checker.bindings.add(info)
        }

        fn leaf(leaf: TypedLeaf) -> TypedExpr {
            Self::unit_expression(TypedExprKind::Leaf(leaf))
        }

        fn unit_expression(kind: TypedExprKind) -> TypedExpr {
            TypedExpr {
                kind,
                ty: Type::unit(),
                span: Self::span(),
            }
        }

        fn span() -> Span {
            Span::new(SourceId::new(0), 0..0)
        }
    }

    #[test]
    fn a_compile_time_only_global_is_rejected() {
        let mut fixture = EmptyCheckerFixture::new();
        assert!(fixture.rejects_a_compile_time_only_global());
    }

    #[test]
    fn an_expression_typed_against_a_guide_counts_as_inferred() {
        let mut checker = EmptyCheckerFixture::new().checker;
        let literal = ExprKind::Leaf(Leaf::Literal(Literal::Bool(true)));
        let child = Expr::new(literal, EmptyCheckerFixture::span());
        let guide = Type::bool();
        let typed = checker.type_child_guided_by(&child, &Expectation::plain(&guide));
        assert!(typed.is_ok());
        assert_eq!(checker.records.checking.inferred_expressions, 1);
    }

    #[test]
    fn a_call_to_a_field_reader_is_a_field_place() {
        let mut fixture = EmptyCheckerFixture::new();
        let read = fixture.field_reader_call("name", "person");
        let place = fixture.checker.field_place(&read);
        assert_eq!(place.as_deref(), Some("(:name person)"));
    }

    #[test]
    fn a_mutable_borrow_coerces_to_a_shared_one() {
        let shared = Type::shared(Type::bool());
        let mutable = Type::mutable(Type::bool());
        let mut checker = EmptyCheckerFixture::new().checker;
        assert!(checker.coerces(&shared, &mutable, EmptyCheckerFixture::span()));
    }
}
