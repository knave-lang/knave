use crate::core::BindingId;
use crate::types::ty::{Scheme, Type};

pub(in crate::types) struct ReceiverScheme<'s> {
    scheme: &'s Scheme,
    trait_binding: BindingId,
}

impl<'s> ReceiverScheme<'s> {
    pub(in crate::types) fn new(scheme: &'s Scheme, trait_binding: BindingId) -> Self {
        Self {
            scheme,
            trait_binding,
        }
    }

    pub(in crate::types) fn written(&self) -> Scheme {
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
