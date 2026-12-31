use super::member_preparation::MemberPreparation;
use super::{ComponentContext, ComponentGeneralization, ComponentSignatures};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::access::{
    DeferralAccess, FactAccess, FormContext, ReportAccess, SchemeAccess, SubstitutionAccess,
};
use crate::types::collection_capabilities::{CollectionReports, DeclarationLowerings};
use crate::types::expectation::Expectation;
use crate::types::forms::{ExpectedChildTyping, UnknownResolution};
use crate::types::graph::Definition;
use crate::types::obligation_discharge::ObligationDischarge;
use crate::types::obligations::{ObligationPass, ObligationScheduler};
use crate::types::pending::DecidedBorrows;
use crate::types::rust_definition::RustDefinition;
use crate::types::rust_scheme_assignment::RustSchemeAssignment;
use crate::types::rust_scheme_context::RustSchemeContext;
use crate::types::ty::{GenericParam, Scheme, Type};
use crate::types::typed::Borrow;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind};

pub(in crate::types) struct ComponentCheck<'c, 'd, C> {
    context: &'c mut C,
    members: &'d [&'d Definition<'d>],
}

struct InferredMember<'d> {
    definition: &'d Definition<'d>,
    value: TypedExpr,
}

impl InferredMember<'_> {
    fn is_monomorphic(&self, signature: Option<&Scheme>) -> bool {
        signature.is_none() && !self.is_function()
    }

    fn is_function(&self) -> bool {
        matches!(self.value.kind, TypedExprKind::Fn(_))
    }
}

impl<'c, 'd, C> ComponentCheck<'c, 'd, C>
where
    C: ComponentContext + CollectionReports + DeclarationLowerings + RustSchemeContext,
{
    pub(in crate::types) fn new(context: &'c mut C, members: &'d [&'d Definition<'d>]) -> Self {
        Self { context, members }
    }

    pub(in crate::types) fn check(&mut self) -> Vec<(BindingId, TypedDefinition)> {
        let (rust_definitions, inferred) = self.split_members();
        self.assign_rust_schemes(&rust_definitions);
        let signatures = MemberPreparation::new(self.context).prepare(&inferred);
        self.open_component();
        let mut typed = self.infer_members(&inferred, &signatures);
        self.close_open_collections();
        self.settle_borrows(&mut typed);
        self.generalize(&typed, &signatures);
        let mut results = self.finish_members(typed, &signatures);
        self.context.group_recording().record(&results);
        results.extend(self.typed_rust_definitions(&rust_definitions));
        self.close_component();
        results
    }

    fn split_members(&self) -> (Vec<RustDefinition<'d>>, Vec<&'d Definition<'d>>) {
        let mut rust_definitions = Vec::new();
        let mut inferred = Vec::new();
        for member in self.members.iter().copied() {
            match RustDefinition::of(member) {
                Some(definition) => rust_definitions.push(definition),
                None => inferred.push(member),
            }
        }
        (rust_definitions, inferred)
    }

    fn assign_rust_schemes(&mut self, rust_definitions: &[RustDefinition]) {
        let mut assignment = RustSchemeAssignment::new(self.context);
        for definition in rust_definitions {
            assignment.assign_rust_scheme(definition);
        }
    }

    fn open_component(&mut self) {
        let group = self.members.iter().map(|member| member.binding);
        self.context.schemes_mut().order.open_component(group);
    }

    fn infer_members(
        &mut self,
        members: &[&'d Definition<'d>],
        signatures: &ComponentSignatures,
    ) -> Vec<InferredMember<'d>> {
        let mut typed = Vec::new();
        for definition in members.iter().copied() {
            match self.infer_member(definition) {
                Ok(value) => typed.push(InferredMember { definition, value }),
                Err(diagnostic) => {
                    let reported = signatures.unrepeated(definition.binding, diagnostic);
                    self.fail_member(definition.binding, reported);
                }
            }
        }
        typed
    }

    fn infer_member(&mut self, member: &Definition) -> Result<TypedExpr, Diagnostic> {
        self.context.enter_member(member.binding);
        let mut session = self.context.session();
        let expected = (session.schemes().component.expected(member.binding)).clone();
        let signature = session.collected().signatures.get(&member.binding);
        let expectation = Expectation::of_definition(&expected, signature);
        session.type_child_against(member.value, expectation)
    }

    fn fail_member(&mut self, binding: BindingId, reported: Option<Diagnostic>) {
        if let Some(diagnostic) = reported {
            self.context.report(diagnostic);
        }
        self.context.fail_definitions([binding]);
        let failed = self.context.generic_declarations().failed_scheme();
        self.context.settle_scheme(binding, failed);
    }

    fn close_open_collections(&mut self) {
        let failed_writes = self.context.session().open_collections().close();
        self.context.report_all(failed_writes);
    }

    fn settle_borrows(&mut self, typed: &mut [InferredMember]) {
        let decided = self.decide_pending_borrows();
        self.context.session().reopened_positions().close();
        for member in typed {
            decided.patch(&mut member.value);
            self.borrow_viewed_result(member);
        }
    }

    fn decide_pending_borrows(&mut self) -> DecidedBorrows {
        let mut session = self.context.session();
        let pending = std::mem::take(&mut session.deferred_mut().borrows.of_arguments);
        let decide = |pending| {
            let decision = session.argument_passing().decide(pending);
            decision.unwrap_or_else(|diagnostic| {
                session.reports_mut().diagnostics.push(diagnostic);
                Borrow::None
            })
        };
        DecidedBorrows::new(pending.iter().map(decide).enumerate().collect())
    }

    fn borrow_viewed_result(&mut self, member: &mut InferredMember) {
        let resolved = self.context.session().resolve(&member.value.ty);
        let Type::Function(kind, parameters, result) = resolved else {
            return;
        };
        if !result.is_held_as_view() {
            return;
        }
        let borrowed = Type::Function(kind, parameters, Box::new(Type::shared(*result)));
        member.value.ty = borrowed.clone();
        let component = &mut self.context.schemes_mut().component;
        component.expect(member.definition.binding, borrowed);
    }

    fn generalize(&mut self, typed: &[InferredMember], signatures: &ComponentSignatures) {
        let mut session = self.context.session();
        ObligationDischarge::new(&mut session).discharge_obligations(ObligationPass::Deferring);
        let values: Vec<(BindingId, &TypedExpr)> = typed
            .iter()
            .map(|member| (member.definition.binding, &member.value))
            .collect();
        ComponentGeneralization::new(&mut session)
            .generalize_component(&values, signatures.most_params());
    }

    fn finish_members(
        &mut self,
        typed: Vec<InferredMember>,
        signatures: &ComponentSignatures,
    ) -> Vec<(BindingId, TypedDefinition)> {
        typed
            .into_iter()
            .map(|member| self.finish_member(member, signatures))
            .collect()
    }

    fn finish_member(
        &mut self,
        member: InferredMember,
        signatures: &ComponentSignatures,
    ) -> (BindingId, TypedDefinition) {
        let binding = member.definition.binding;
        let signature = signatures.get(binding);
        let scheme = self.finish_scheme(&member, signature);
        if member.is_monomorphic(signature) {
            self.hold_monomorphic(&scheme);
        }
        self.context.settle_scheme(binding, scheme.clone());
        let definition = TypedDefinition {
            binding,
            scheme,
            value: member.value,
            span: member.definition.span,
            written_result: signatures.writes_function_result(binding),
        };
        (binding, definition)
    }

    fn finish_scheme(&mut self, member: &InferredMember, signature: Option<&Scheme>) -> Scheme {
        let mut types = InferredTypes::new(self.context.session());
        let inferred = types.of_member(member.definition.binding);
        if let Some(signature) = signature {
            return Scheme {
                lifetimes: signature.lifetimes.clone(),
                params: signature.params.clone(),
                body: inferred,
            };
        }
        if member.is_function() {
            return Scheme {
                lifetimes: Vec::new(),
                params: types.params_of(&inferred),
                body: inferred,
            };
        }
        Scheme::monomorphic(types.of_value(inferred))
    }

    fn hold_monomorphic(&mut self, scheme: &Scheme) {
        let component = &mut self.context.schemes_mut().component;
        component.hold_monomorphic(scheme.body.clone());
    }

    fn typed_rust_definitions(
        &self,
        rust_definitions: &[RustDefinition],
    ) -> Vec<(BindingId, TypedDefinition)> {
        let schemes = &self.context.schemes().schemes;
        rust_definitions
            .iter()
            .filter_map(|definition| definition.typed_in(schemes))
            .collect()
    }

    fn close_component(&mut self) {
        ObligationScheduler::new(self.context.session().unifier_mut()).set_aside();
        let schemes = self.context.schemes_mut();
        schemes.component.clear();
        schemes.order.close_component();
    }
}

struct InferredTypes<S> {
    session: S,
}

impl<S: FormContext> InferredTypes<S> {
    fn new(session: S) -> Self {
        Self { session }
    }

    fn of_member(&self, member: BindingId) -> Type {
        let expected = self.session.schemes().component.expected(member);
        self.session.resolve(expected)
    }

    fn of_value(&mut self, inferred: Type) -> Type {
        if !self.session.collected().checking_facts.checks_macro_code() {
            return inferred;
        }
        let settled = self.session.result_settlement().of_definition(&inferred);
        settled.unwrap_or(inferred)
    }

    fn params_of(&self, inferred: &Type) -> Vec<GenericParam> {
        let mut params = self.session.scheme_generics().mentioned_in(inferred);
        for bound in params.iter_mut().flat_map(|param| &mut param.bounds) {
            let argument = bound.argument.as_ref();
            bound.argument = argument.map(|argument| self.session.resolve(argument));
        }
        params
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::ComponentCheck;
    use crate::core::{
        BindingArena, BindingId, BindingInfo, BindingKind, Block, BodyItem, Expr, ExprKind, Lambda,
        Leaf, Literal, ModuleId, PrimitiveType, TypeExpr, TypeExprKind,
    };
    use crate::types::checker::TypeChecker;
    use crate::types::graph::Definition;
    use crate::types::macros::MacroCallSites;
    use crate::types::ty::Type;
    use crate::types::{DroppedInlineSchemes, TypedDefinition};

    struct CheckedMember {
        checker: TypeChecker,
    }

    impl CheckedMember {
        const MEMBER: BindingId = BindingId::from_index(0);

        fn new() -> Self {
            let mut bindings = BindingArena::default();
            let kind = BindingKind::Global(ModuleId::new(0));
            bindings.add(BindingInfo::new("member".into(), kind, None));
            Self {
                checker: TypeChecker::new::<DroppedInlineSchemes>(bindings),
            }
        }

        fn signed_as_bool() -> Self {
            let mut member = Self::new();
            let span = MacroCallSites::span(0);
            let signature = TypeExpr::new(TypeExprKind::Primitive(PrimitiveType::Bool), span);
            let signatures = &mut member.checker.collected.signatures;
            signatures.insert(Self::MEMBER, (signature, span));
            member
        }

        fn check(&mut self, value: &Expr) -> Vec<(BindingId, TypedDefinition)> {
            let member = Definition {
                binding: Self::MEMBER,
                value,
                span: MacroCallSites::span(0),
            };
            ComponentCheck::new(&mut self.checker, &[&member]).check()
        }

        fn held_types(&self) -> &[Type] {
            self.checker.schemes.component.monomorphic()
        }

        fn truth() -> Expr {
            let literal = Leaf::Literal(Literal::Bool(true));
            Expr::new(ExprKind::Leaf(literal), MacroCallSites::span(0))
        }

        fn function() -> Expr {
            let body = Block {
                items: vec![BodyItem::Expr(Self::truth())],
            };
            let lambda = Lambda::new(Vec::new(), body);
            Expr::new(ExprKind::Fn(Rc::new(lambda)), MacroCallSites::span(0))
        }
    }

    #[test]
    fn a_checked_component_is_no_longer_the_recursive_group() {
        let mut member = CheckedMember::new();
        assert_eq!(member.check(&CheckedMember::truth()).len(), 1);
        assert!(member.checker.schemes.order.recursive_group().is_empty());
    }

    #[test]
    fn the_type_of_an_unsigned_value_is_held() {
        let mut member = CheckedMember::new();
        member.check(&CheckedMember::truth());
        assert_eq!(member.held_types(), [Type::Primitive(PrimitiveType::Bool)]);
    }

    #[test]
    fn the_type_of_a_signed_value_is_not_held() {
        let mut member = CheckedMember::signed_as_bool();
        assert_eq!(member.check(&CheckedMember::truth()).len(), 1);
        assert!(member.held_types().is_empty());
    }

    #[test]
    fn the_type_of_an_unsigned_function_is_not_held() {
        let mut member = CheckedMember::new();
        assert_eq!(member.check(&CheckedMember::function()).len(), 1);
        assert!(member.held_types().is_empty());
    }
}
