use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::TextSpelling;
use crate::types::checker::TypeChecker;
use crate::types::forms::GlobalReferences;
use crate::types::problems::{DestructorProblems, TypeProblems};
use crate::types::result_reopening::ResultReopening;
use crate::types::ty::{Scheme, Type};

impl GlobalReferences for TypeChecker {
    fn is_unchecked(&self, binding: BindingId) -> bool {
        self.schemes.order.is_unchecked(binding)
    }

    fn uncallable_method_problem(
        &self,
        binding: BindingId,
        name: &str,
        span: Span,
    ) -> Option<Diagnostic> {
        let traits = self.declarations.traits();
        let defining_trait = traits.methods().trait_defining(binding);
        if defining_trait.is_some_and(|defining| traits.rust_paths().is_destructor(defining)) {
            return Some(DestructorProblems::called(name, span));
        }
        let method = self
            .collected
            .checking_facts
            .selfless_methods
            .get(binding)?;
        let scheme = self
            .schemes
            .schemes
            .scheme(binding)
            .expect("a trait method has a scheme before any call");
        let replacement = (self.display().with_text(TextSpelling::Representation))
            .scheme(&ReceiverScheme::new(scheme, method.trait_binding()).written());
        Some(TypeProblems::selfless_method_call(
            self.bindings.get(method.trait_binding()).name(),
            name,
            &replacement,
            span,
            method.signature(),
        ))
    }

    fn referenced_global(&mut self, binding: BindingId, span: Span) -> BindingId {
        let copies = &mut self.collected.copies;
        copies.calls.callee_at(binding, span, &copies.copied)
    }

    fn global_type(&mut self, binding: BindingId) -> Type {
        let instantiated = self.global_types().of(binding);
        if !(self.collected.literals.literal_defaults()).defaults_result_of(binding) {
            return instantiated;
        }
        self.unifier.reopen_defaulted_result(instantiated, binding)
    }
}

struct ReceiverScheme<'s> {
    scheme: &'s Scheme,
    trait_binding: BindingId,
}

impl<'s> ReceiverScheme<'s> {
    fn new(scheme: &'s Scheme, trait_binding: BindingId) -> Self {
        Self {
            scheme,
            trait_binding,
        }
    }

    fn written(&self) -> Scheme {
        let Type::Function(kind, parameters, result) = &self.scheme.body else {
            return self.scheme.clone();
        };
        let mut params = self.scheme.params.clone();
        let receiver = params.remove(self.receiver_position());
        let receiver = Type::shared(Type::Generic(receiver.id));
        let parameters = std::iter::once(receiver)
            .chain(parameters.iter().cloned())
            .collect();
        Scheme {
            lifetimes: self.scheme.lifetimes.clone(),
            params,
            body: Type::Function(*kind, parameters, result.clone()),
        }
    }

    fn receiver_position(&self) -> usize {
        self.scheme
            .params
            .iter()
            .position(|param| {
                param
                    .bounds
                    .iter()
                    .any(|bound| bound.binding == self.trait_binding)
            })
            .expect("a trait method's scheme binds its trait's `self`")
    }
}
