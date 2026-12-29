use super::{ImplSource, Instance};
use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed_trait::TypedTrait;
use crate::types::typed_trait_impl::TypedTraitImpl;
use crate::types::typed_trait_method::TypedTraitMethod;

pub(super) struct AppliedImpl<'p> {
    source: ImplSource<'p>,
    arguments: Vec<Type>,
    implementor: Type,
}

impl<'p> AppliedImpl<'p> {
    pub(super) fn new(source: ImplSource<'p>, arguments: Vec<Type>, implementor: Type) -> Self {
        Self {
            source,
            arguments,
            implementor,
        }
    }

    pub(super) fn declaring(&self) -> Option<&'p TypedTrait> {
        self.source.declaring
    }

    pub(super) fn implementation(&self) -> &'p TypedTraitImpl {
        self.source.implementation
    }

    pub(super) fn arguments(&self) -> &[Type] {
        &self.arguments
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
