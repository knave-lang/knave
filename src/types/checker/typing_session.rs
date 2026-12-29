mod binding_access;
mod child_typing;
mod declaration_access;
mod deferral_access;
mod expected_child_typing;
mod fact_access;
mod generic_access;
mod operand_typing;
mod record_access;
mod recovered_child;
mod report_access;
mod scheme_access;
mod scope_access;
mod substitution_access;

use crate::core::BindingArena;
use crate::types::body_scope::BodyScope;
use crate::types::collected_facts::CollectedFacts;
use crate::types::declarations::Declarations;
use crate::types::deferred_decisions::DeferredDecisions;
use crate::types::generic_registry::GenericRegistry;
use crate::types::reports::Reports;
use crate::types::scheme_environment::SchemeEnvironment;
use crate::types::typing_records::TypingRecords;
use crate::types::unifier::Unifier;

pub(in crate::types) struct TypingSession<'s> {
    pub(super) bindings: &'s mut BindingArena,
    pub(super) declarations: &'s Declarations,
    pub(super) unifier: &'s mut Unifier,
    pub(super) generics: &'s mut GenericRegistry,
    pub(super) collected: &'s mut CollectedFacts,
    pub(super) schemes: &'s mut SchemeEnvironment,
    pub(super) deferred: &'s mut DeferredDecisions,
    pub(super) records: &'s mut TypingRecords,
    pub(super) reports: &'s mut Reports,
    pub(super) scope: BodyScope,
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use crate::core::{
        BindingArena, BindingId, BindingInfo, BindingKind, Expr, ExprKind, Leaf, Literal, ModuleId,
    };
    use crate::source::{SourceId, Span};
    use crate::types::DroppedInlineSchemes;
    use crate::types::checker::TypeChecker;
    use crate::types::definition_order::DefinitionOrder;
    use crate::types::expectation::Expectation;
    use crate::types::forms::{
        ExpectedChildTyping, ExpressionForm, PlaceReads, TypeCoercions, VariableReference,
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
                .type_against(&mut self.checker.session(), None)
                .is_err()
        }

        fn field_reader_call(&mut self, label: &str, local: &str) -> TypedExpr {
            let reader = self.field_reader(label);
            let argument = TypedArgument {
                value: Self::leaf(TypedLeaf::Local(self.binding(local, BindingKind::Local))),
                borrow: Borrow::None,
            };
            let callee = Box::new(Self::leaf(TypedLeaf::Global(reader, None)));
            Self::unit_expression(TypedExprKind::Call(callee, vec![argument].into()))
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
        let typed = checker
            .session()
            .type_child_guided_by(&child, &Expectation::plain(&guide));
        assert!(typed.is_ok());
        assert_eq!(checker.records.checking.inferred_expressions, 1);
    }

    #[test]
    fn a_call_to_a_field_reader_is_a_field_place() {
        let mut fixture = EmptyCheckerFixture::new();
        let read = fixture.field_reader_call("name", "person");
        let place = fixture.checker.session().field_place(&read);
        assert_eq!(place.as_deref(), Some("(:name person)"));
    }

    #[test]
    fn a_mutable_borrow_coerces_to_a_shared_one() {
        let shared = Type::shared(Type::bool());
        let mutable = Type::mutable(Type::bool());
        let mut checker = EmptyCheckerFixture::new().checker;
        assert!(
            checker
                .session()
                .coerces(&shared, &mutable, EmptyCheckerFixture::span())
        );
    }
}
