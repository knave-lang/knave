use super::passed_types::PassedTypes;
use super::passing_facts::PassingFacts;
use super::passing_tables::PassingTables;
use super::view_argument_borrows::ViewArgumentBorrows;
use super::written_receiver::WrittenReceiver;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::RustType;
use crate::types::borrow_rules::BorrowRules;
use crate::types::call_loans::CallLoans;
use crate::types::deferred_decisions::DeferredDecisions;
use crate::types::pending::PendingBorrow;
use crate::types::pending_borrow_decision::PendingBorrowDecision;
use crate::types::place_types::PlaceTypes;
use crate::types::problems::MutBorrowProblems;
use crate::types::ty::{Type, TypeVar};
use crate::types::typed::Borrow;
use crate::types::typed::TypedArgument;
use crate::types::typed::TypedExpr;
use crate::types::unifier::Unifier;

pub(in crate::types) struct ArgumentPassing<'a> {
    tables: PassingTables<'a>,
    unifier: &'a mut Unifier,
    deferred: &'a mut DeferredDecisions,
}

impl<'a> ArgumentPassing<'a> {
    pub(in crate::types) fn new(
        tables: PassingTables<'a>,
        unifier: &'a mut Unifier,
        deferred: &'a mut DeferredDecisions,
    ) -> Self {
        Self {
            tables,
            unifier,
            deferred,
        }
    }

    pub(in crate::types) fn pass_argument(
        &mut self,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        let parameter = self.unifier.shallow(parameter);
        let argument = self.slice_argument(&parameter, &value.ty, value.span);
        if self.facts().passes_as_written(value) {
            return self
                .rules()
                .fit(&parameter, &argument, value.span)
                .map(|()| Borrow::None);
        }
        let passed = PassedTypes {
            parameter: &parameter,
            argument: &argument,
        };
        match (&parameter, &argument) {
            (Type::Ref(_, inner), found) if !found.is_reference() => {
                self.pass_unborrowed_to_shared(inner, &passed, value)
            }
            (Type::Mut(_, inner), _) => self.pass_mut_argument(inner, &passed, value),
            (Type::Var(var), Type::Ref(_, _)) if self.facts().referent_unknown(&argument) => {
                Ok(self.defer_borrow(*var, &argument, value.span))
            }
            (Type::Var(var), Type::Var(_)) if self.dereference_result_unknown(value) => {
                Ok(self.defer_borrow(*var, &argument, value.span))
            }
            _ => self.rules().pass_types(&parameter, &argument, value.span),
        }
    }

    pub(in crate::types) fn pass_held_view(
        &mut self,
        callee: Option<&TypedExpr>,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Option<Result<Borrow, Diagnostic>> {
        let extra = self.layers_beside_held_view(callee, parameter, value)?;
        Some(match extra.checked_sub(1) {
            Some(layers) => self.pass_view_under(parameter, value, layers),
            None => self.borrow_held_view(parameter, value),
        })
    }

    pub(in crate::types) fn decide(
        &mut self,
        pending: &PendingBorrow,
    ) -> Result<Borrow, Diagnostic> {
        PendingBorrowDecision::new(self.tables, self.unifier).decide(pending)
    }

    pub(in crate::types) fn write_view_borrows(
        &self,
        callee: &mut TypedExpr,
        arguments: &mut [TypedArgument],
    ) {
        ViewArgumentBorrows::new(self.tables, self.unifier).write_borrows(callee, arguments);
    }

    fn layers_beside_held_view(
        &self,
        callee: Option<&TypedExpr>,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Option<usize> {
        let callee = callee?;
        if !self.may_collapse(parameter) || self.facts().passes_as_written(value) {
            return None;
        }
        let parameter = self.unifier.resolve(parameter);
        let argument = self.unifier.resolve(&value.ty);
        let Type::Var(variable) = parameter.innermost_referent() else {
            return None;
        };
        let extra = argument
            .reference_depth()
            .checked_sub(parameter.reference_depth())?;
        let holds_view = self
            .tables
            .declared_types()
            .is_held_as_view(argument.innermost_referent())
            && (self.tables.collected.body_held_types).call_holds(
                callee,
                &Type::Var(*variable),
                self.unifier,
            );
        holds_view.then_some(extra)
    }

    fn borrow_held_view(
        &mut self,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        let borrowed = Type::shared(self.unifier.resolve(&value.ty));
        self.rules()
            .fit(parameter, &borrowed, value.span)
            .map(|()| Borrow::Shared)
    }

    fn pass_view_under(
        &mut self,
        parameter: &Type,
        value: &TypedExpr,
        layers: usize,
    ) -> Result<Borrow, Diagnostic> {
        let argument = self.unifier.resolve(&value.ty);
        let view = BorrowRules::without_references(&argument, layers);
        let borrow = match layers {
            0 => Borrow::None,
            _ => Borrow::Collapse(layers),
        };
        self.rules()
            .fit(parameter, &view, value.span)
            .map(|()| borrow)
    }

    fn pass_unborrowed_to_shared(
        &mut self,
        inner: &Type,
        passed: &PassedTypes<'_>,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        if self.takes_the_reference_whole(inner, passed.argument) {
            return self
                .rules()
                .fit(passed.parameter, passed.argument, value.span)
                .map(|()| Borrow::None);
        }
        if let Some(help) = self
            .facts()
            .string_as_str_help(inner, passed.argument, value)
        {
            let mismatch = self
                .rules()
                .plain_mismatch(inner, passed.argument, value.span);
            return Err(mismatch.with_help(help));
        }
        self.rules()
            .fit(inner, passed.argument, value.span)
            .map(|()| Borrow::Shared)
    }

    fn takes_the_reference_whole(&self, referent: &Type, argument: &Type) -> bool {
        matches!(argument, Type::Var(_)) && self.unifier.shallow(referent).is_reference()
    }

    fn pass_mut_argument(
        &mut self,
        inner: &Type,
        passed: &PassedTypes<'_>,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        let place = PlaceTypes::new(self.unifier, self.tables.declared_types()).changed(value);
        if value.is_place() && (!place.is_reference() || CallLoans::lent(&place)) {
            return self
                .rules()
                .fit(inner, &place, value.span)
                .map(|()| Borrow::Mutable);
        }
        if !value.is_place() && !passed.argument.is_reference() {
            return Err(MutBorrowProblems::mut_borrow_of_copy(
                value.span,
                self.facts().field_place(value),
            ));
        }
        let found = if value.is_place() {
            &place
        } else {
            passed.argument
        };
        self.rules().pass_types(passed.parameter, found, value.span)
    }

    fn slice_argument(&mut self, parameter: &Type, argument: &Type, span: Span) -> Type {
        let found = self.unifier.resolve(argument);
        match (parameter, &found) {
            (Type::Ref(_, expected), Type::Ref(_, referent)) => {
                Type::shared(self.vector_before_slice(expected, referent, span))
            }
            (Type::Ref(_, expected), referent) if !referent.is_reference() => {
                self.vector_before_slice(expected, referent, span)
            }
            _ => found,
        }
    }

    fn vector_before_slice(&mut self, expected: &Type, found: &Type, span: Span) -> Type {
        let Type::Named(slice, _) = self.unifier.shallow(expected) else {
            return found.clone();
        };
        let Type::Var(_) = found else {
            return found.clone();
        };
        if !self.tables.declarations.types().rust_types.is_slice(slice) {
            return found.clone();
        }
        let Some(vector) = self
            .tables
            .declarations
            .types()
            .rust_types
            .binding_with_template(RustType::VECTOR_TEMPLATE)
        else {
            return found.clone();
        };
        let element = self.unifier.fresh();
        match self
            .unifier
            .unify(found, &Type::Named(vector, vec![element]), span)
        {
            Ok(()) => self.unifier.resolve(found),
            Err(_) => found.clone(),
        }
    }

    fn defer_borrow(&mut self, var: TypeVar, argument: &Type, span: Span) -> Borrow {
        self.deferred.borrows.of_arguments.push(PendingBorrow {
            var,
            argument: argument.clone(),
            span,
        });
        Borrow::Pending(self.deferred.borrows.of_arguments.len() - 1)
    }

    fn may_collapse(&self, parameter: &Type) -> bool {
        matches!(self.unifier.shallow(parameter), Type::Ref(..))
    }

    fn dereference_result_unknown(&self, value: &TypedExpr) -> bool {
        value.kind.is_dereference()
            && self
                .facts()
                .referent_unknown(&self.unifier.resolve(&value.ty))
    }

    pub(in crate::types) fn written_receiver(&mut self) -> WrittenReceiver<'_> {
        WrittenReceiver::new(self.tables, self.unifier)
    }

    fn rules(&mut self) -> BorrowRules<'_, 'a> {
        BorrowRules::new(self.tables, self.unifier)
    }

    fn facts(&self) -> PassingFacts<'_> {
        PassingFacts::new(self.tables, self.unifier)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use crate::core::{PrimitiveType, RustTemplate, TextOrigin, TypeExpr, TypeExprKind};
    use crate::types::passing::PassingFixture;
    use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};
    use crate::types::{ClosureKind, Type};

    struct ViewBorrowFixture {
        passing: PassingFixture,
    }

    impl ViewBorrowFixture {
        const TEMPLATE: &str = "fallback({0}, {1})";

        fn new() -> Self {
            Self {
                passing: PassingFixture::new(),
            }
        }

        fn view() -> Type {
            Type::shared(Type::Primitive(PrimitiveType::Str))
        }

        fn holding_callee(&self, leaf: TypedLeaf) -> TypedExpr {
            let held = Type::Named(self.passing.binding("option"), vec![Self::view()]);
            let parameters = vec![Type::shared(Self::view()), held];
            TypedExpr {
                kind: TypedExprKind::Leaf(leaf),
                ty: Type::Function(ClosureKind::Fn, parameters, Box::new(Type::unit())),
                span: PassingFixture::span(),
            }
        }

        fn template() -> TypedLeaf {
            TypedLeaf::Rust(Rc::new(RustTemplate {
                template: Rc::from(Self::TEMPLATE),
                type_expr: TypeExpr::new(
                    TypeExprKind::Primitive(PrimitiveType::I64),
                    PassingFixture::span(),
                ),
                clauses: Vec::new(),
                origin: TextOrigin::Written,
            }))
        }

        fn written_view_after_call_to(&mut self, leaf: TypedLeaf) -> TypedArgument {
            let mut callee = self.holding_callee(leaf);
            let mut arguments = [TypedArgument {
                value: self.passing.local(Self::view()),
                borrow: Borrow::Shared,
            }];
            (self.passing.argument_passing()).write_view_borrows(&mut callee, &mut arguments);
            let [argument] = arguments;
            argument
        }
    }

    #[test]
    fn a_held_view_passed_to_a_closure_takes_a_written_borrow() {
        let mut fixture = ViewBorrowFixture::new();
        let local = TypedLeaf::Local(fixture.passing.binding("main"));
        let argument = fixture.written_view_after_call_to(local);
        assert!(matches!(argument.value.kind, TypedExprKind::Borrow(..)));
        assert_eq!(argument.borrow, Borrow::None);
    }

    #[test]
    fn a_held_view_passed_to_a_template_stays_as_written() {
        let mut fixture = ViewBorrowFixture::new();
        let argument = fixture.written_view_after_call_to(ViewBorrowFixture::template());
        assert!(matches!(argument.value.kind, TypedExprKind::Leaf(_)));
        assert_eq!(argument.borrow, Borrow::Shared);
    }

    #[test]
    fn an_unknown_referent_defers_its_borrow() {
        let mut fixture = PassingFixture::new();
        let parameter = fixture.unifier().fresh();
        let open = fixture.unifier().fresh();
        let value = fixture.call_result(Type::shared(open));
        let passed = fixture.argument_passing().pass_argument(&parameter, &value);
        assert_eq!(passed.expect("the argument passes"), Borrow::Pending(0));
        assert_eq!(fixture.deferred().borrows.of_arguments.len(), 1);
    }

    #[test]
    fn a_value_passes_borrowed_to_a_ref_parameter() {
        let mut fixture = PassingFixture::new();
        let parameter = Type::shared(PassingFixture::int());
        let value = fixture.call_result(PassingFixture::int());
        let passed = fixture.argument_passing().pass_argument(&parameter, &value);
        assert_eq!(passed.expect("the argument passes"), Borrow::Shared);
    }

    #[test]
    fn an_unknown_value_takes_a_reference_to_a_reference_parameter_as_written() {
        let mut fixture = PassingFixture::new();
        let parameter = Type::shared(Type::shared(PassingFixture::int()));
        let open = fixture.unifier().fresh();
        let value = fixture.call_result(open.clone());
        let passed = fixture.argument_passing().pass_argument(&parameter, &value);
        assert_eq!(passed.expect("the argument passes"), Borrow::None);
        assert_eq!(fixture.unifier().resolve(&open), parameter);
    }

    #[test]
    fn an_unknown_value_passes_borrowed_to_a_ref_parameter() {
        let mut fixture = PassingFixture::new();
        let parameter = Type::shared(PassingFixture::int());
        let open = fixture.unifier().fresh();
        let value = fixture.call_result(open.clone());
        let passed = fixture.argument_passing().pass_argument(&parameter, &value);
        assert_eq!(passed.expect("the argument passes"), Borrow::Shared);
        assert_eq!(fixture.unifier().resolve(&open), PassingFixture::int());
    }

    #[test]
    fn a_call_result_cannot_pass_to_a_mut_parameter() {
        let mut fixture = PassingFixture::new();
        let parameter = Type::mutable(PassingFixture::int());
        let value = fixture.call_result(PassingFixture::int());
        let passed = fixture.argument_passing().pass_argument(&parameter, &value);
        let diagnostic = passed.expect_err("a copy is no place");
        assert_eq!(
            diagnostic.title(),
            "this argument is a copy, so changing it changes nothing"
        );
    }

    #[test]
    fn a_local_passes_mutably_to_a_mut_parameter() {
        let mut fixture = PassingFixture::new();
        let parameter = Type::mutable(PassingFixture::int());
        let value = fixture.local(PassingFixture::int());
        let passed = fixture.argument_passing().pass_argument(&parameter, &value);
        assert_eq!(passed.expect("the argument passes"), Borrow::Mutable);
    }
}
