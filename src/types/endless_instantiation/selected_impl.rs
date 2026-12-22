use super::Instance;
use crate::core::{BindingArena, BindingId};
use crate::types::obligations::{Implementor, ImplementorMatch, PatternMatch};
use crate::types::ty::{Scheme, Type};
use crate::types::typed_trait::TypedTrait;
use crate::types::typed_trait_impl::TypedTraitImpl;
use crate::types::typed_trait_method::TypedTraitMethod;

#[derive(Clone, Copy)]
pub(super) struct ImplSource<'p> {
    pub(super) implementation: &'p TypedTraitImpl,
    pub(super) declaring: Option<&'p TypedTrait>,
    pub(super) bindings: &'p BindingArena,
}

pub(super) struct SelectedImpl<'p> {
    source: ImplSource<'p>,
    arguments: Vec<Type>,
    implementor: Type,
}

impl<'p> SelectedImpl<'p> {
    pub(super) fn of(source: ImplSource<'p>, implementor: &Type) -> Option<Self> {
        let implementation = source.implementation;
        if !implementation.implementor.shares_head_with(implementor) {
            return None;
        }
        let row = Implementor {
            scheme: Scheme {
                lifetimes: Vec::new(),
                params: implementation.params.clone(),
                body: implementation.implementor.clone(),
            },
            argument: None,
        };
        let fit = ImplementorMatch::match_pattern(&row, &row.scheme.body, implementor);
        let PatternMatch::Matched(mut bound) = fit else {
            return None;
        };
        let params = implementation.params.iter();
        Some(Self {
            source,
            arguments: params.map_while(|param| bound.remove(&param.id)).collect(),
            implementor: implementor.clone(),
        })
    }

    pub(super) fn declaring(&self) -> Option<&'p TypedTrait> {
        self.source.declaring
    }

    pub(super) fn only_method(&self) -> Option<Instance> {
        let Some(declaring) = self.source.declaring else {
            return self.only_written_method();
        };
        match declaring.methods.as_slice() {
            [only] => self.compiled(only),
            _ => None,
        }
    }

    pub(super) fn compiled(&self, method: &TypedTraitMethod) -> Option<Instance> {
        match self.overriding(method.binding) {
            Some(written) => Some(Instance::of_method(written, &self.arguments)),
            None => {
                let implementor = std::slice::from_ref(&self.implementor);
                Some(Instance::of_method(method.default?, implementor))
            }
        }
    }

    fn only_written_method(&self) -> Option<Instance> {
        match self.source.implementation.methods.as_slice() {
            [only] => Some(Instance::of_method(only.binding, &self.arguments)),
            _ => None,
        }
    }

    fn overriding(&self, method: BindingId) -> Option<BindingId> {
        let bindings = self.source.bindings;
        let name = bindings.get(method).name();
        let written = self.source.implementation.methods.iter();
        let mut written = written.map(|method| method.binding);
        written.find(|written| bindings.get(*written).name() == name)
    }
}
