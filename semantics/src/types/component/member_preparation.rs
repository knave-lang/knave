use super::{ComponentContext, ComponentSignatures};
use crate::core::{BindingId, BindingKind, ClosureKind, ExprKind, PrimitiveType, TypeExpr};
use crate::diagnostic::Diagnostic;
use crate::types::access::{
    DeclarationAccess, DeferralAccess, FactAccess, GenericAccess, ReportAccess, SchemeAccess,
};
use crate::types::forms::{Bindings, Unknowns};
use crate::types::generalization::MentionedGenerics;
use crate::types::graph::Definition;
use crate::types::ty::{GenericParam, Scheme, Type};

pub(super) struct MemberPreparation<'c, C> {
    context: &'c mut C,
    signatures: ComponentSignatures,
}

impl<'c, C: ComponentContext> MemberPreparation<'c, C> {
    pub(super) fn new(context: &'c mut C) -> Self {
        Self {
            context,
            signatures: ComponentSignatures::default(),
        }
    }

    pub(super) fn prepare(mut self, members: &[&Definition]) -> ComponentSignatures {
        for member in members {
            self.prepare_member(member);
        }
        self.signatures
    }

    fn prepare_member(&mut self, member: &Definition) {
        if let Some(signature) = self.written_signature(member.binding) {
            self.expect_signature(member.binding, &signature);
            return;
        }
        let expected = match self.pinned_type(member.binding) {
            Some(pinned) => self.reopened_type(&pinned, member),
            None => self.unwritten_shape(member),
        };
        self.expect(member.binding, expected);
    }

    fn written_signature(&mut self, binding: BindingId) -> Option<TypeExpr> {
        let session = self.context.session();
        let written = session.collected().signatures.get(&binding);
        written.map(|(signature, _)| signature.clone())
    }

    fn expect_signature(&mut self, binding: BindingId, signature: &TypeExpr) {
        match self.lower_reporting_unheld(signature, binding) {
            Ok(scheme) => self.accept_signature(binding, scheme),
            Err(refusal) => self.refuse_signature(binding, refusal),
        }
    }

    fn lower_reporting_unheld(
        &mut self,
        signature: &TypeExpr,
        binding: BindingId,
    ) -> Result<Scheme, Diagnostic> {
        let mut session = self.context.session();
        let lowered = (session.written_schemes()).lower_signature(signature, binding)?;
        Ok(lowered.reported_into(&mut session.reports_mut().diagnostics))
    }

    fn accept_signature(&mut self, binding: BindingId, scheme: Scheme) {
        if self.is_impl_method(binding) {
            self.mark_impl_generics(&scheme.params);
        }
        self.expect(binding, scheme.body.clone());
        self.signatures.record_lowered(binding, scheme);
    }

    fn is_impl_method(&mut self, binding: BindingId) -> bool {
        let session = self.context.session();
        let impl_methods = &session.declarations().traits().impl_methods;
        impl_methods.contains_key(&binding)
    }

    fn mark_impl_generics(&mut self, params: &[GenericParam]) {
        let implied_bounds = &mut self.context.schemes_mut().implied_bounds;
        implied_bounds.mark_impl_generics(params);
    }

    fn refuse_signature(&mut self, binding: BindingId, refusal: Diagnostic) {
        self.signatures.record_refusal(binding, &refusal);
        (self.context.session().reports_mut().diagnostics).push(refusal);
        let unknown = self.context.session().fresh();
        self.expect(binding, unknown);
    }

    fn pinned_type(&mut self, binding: BindingId) -> Option<Type> {
        let session = self.context.session();
        session.schemes().schemes.pinned(binding).cloned()
    }

    fn reopened_type(&mut self, pinned: &Type, member: &Definition) -> Type {
        let pinned = self.open_unpinned_parameters(pinned);
        let mut session = self.context.session();
        (session.reopened_positions()).reopen_borrowed_copies(pinned, member.span)
    }

    fn open_unpinned_parameters(&mut self, pinned: &Type) -> Type {
        let mut session = self.context.session();
        let fresh = MentionedGenerics::of(pinned)
            .into_ids()
            .into_iter()
            .map(|generic| (generic, session.fresh()))
            .collect();
        pinned.substitute(&fresh)
    }

    fn unwritten_shape(&mut self, member: &Definition) -> Type {
        let mut session = self.context.session();
        let ExprKind::Fn(lambda) = member.value.kind() else {
            return session.fresh();
        };
        let mut part = || match session.binding_kind(member.binding) {
            BindingKind::Macro(_) => Type::Primitive(PrimitiveType::Form),
            _ => session.fresh(),
        };
        let parameters = lambda.params.iter().map(|_| part()).collect();
        Type::Function(ClosureKind::Fn, parameters, Box::new(part()))
    }

    fn expect(&mut self, binding: BindingId, ty: Type) {
        self.context.schemes_mut().component.expect(binding, ty);
    }
}
