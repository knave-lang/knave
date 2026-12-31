use super::ImplSource;
use crate::core::BindingId;
use crate::types::instantiation::Instance;
use crate::types::ty::Type;
use crate::types::typed::{TypedTrait, TypedTraitImpl, TypedTraitMethod};

pub(in crate::types::instantiation) struct AppliedImpl<'p> {
    source: ImplSource<'p>,
    arguments: Vec<Type>,
    implementor: Type,
}

impl<'p> AppliedImpl<'p> {
    pub(in crate::types::instantiation) fn new(
        source: ImplSource<'p>,
        arguments: Vec<Type>,
        implementor: Type,
    ) -> Self {
        Self {
            source,
            arguments,
            implementor,
        }
    }

    pub(in crate::types::instantiation) fn declaring(&self) -> Option<&'p TypedTrait> {
        self.source.declaring
    }

    pub(in crate::types::instantiation) fn implementation(&self) -> &'p TypedTraitImpl {
        self.source.implementation
    }

    pub(in crate::types::instantiation) fn arguments(&self) -> &[Type] {
        &self.arguments
    }

    pub(in crate::types::instantiation) fn only_method(&self) -> Option<Instance> {
        let Some(declaring) = self.source.declaring else {
            return self.only_written_method();
        };
        match declaring.methods.as_slice() {
            [only] => self.compiled(only),
            _ => None,
        }
    }

    pub(in crate::types::instantiation) fn compiled(
        &self,
        method: &TypedTraitMethod,
    ) -> Option<Instance> {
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
