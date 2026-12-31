use super::{AppliedImpl, DeclaredMethod, ImplSource};
use crate::core::BindingId;
use crate::types::instantiation::Instance;
use crate::types::program::DefinitionTable;
use crate::types::traits::ImplSearch;
use crate::types::ty::{Bound, Type};
use crate::types::typed::{
    TypedDefinition, TypedProgram, TypedTrait, TypedTraitImpl, TypedTraitMethod,
};

pub(in crate::types::instantiation) struct Implementations<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
}

impl<'p> Implementations<'p> {
    pub(in crate::types::instantiation) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
        }
    }

    pub(in crate::types::instantiation) fn definition(
        &self,
        binding: BindingId,
    ) -> Option<&'p TypedDefinition> {
        self.definitions.definition(binding)
    }

    pub(in crate::types::instantiation) fn implementing(
        &self,
        method: BindingId,
    ) -> Option<&'p TypedTraitImpl> {
        let mut impls = self.program.declarations.traits().impls().iter();
        impls.find(|implementation| {
            let mut methods = implementation.methods.iter();
            methods.any(|implemented| implemented.binding == method)
        })
    }

    pub(in crate::types::instantiation) fn selected(
        &self,
        trait_binding: BindingId,
        implementor: &Type,
    ) -> Option<AppliedImpl<'p>> {
        let traits = self.program.declarations.traits();
        let found = ImplSearch::new(traits).find(trait_binding, implementor)?;
        let implementation = found.position.among(traits.impls());
        let source = ImplSource {
            implementation,
            declaring: self.declaring(implementation.trait_binding),
            bindings: &self.program.bindings,
        };
        Some(AppliedImpl::new(
            source,
            found.arguments,
            implementor.clone(),
        ))
    }

    pub(in crate::types::instantiation) fn declared_method(
        &self,
        method: BindingId,
    ) -> Option<DeclaredMethod<'p>> {
        let methods = self.program.declarations.traits().methods();
        let declaring = self.declaring(methods.trait_defining(method)?)?;
        let mut declared = declaring.methods.iter();
        let declaration = declared
            .find(|declared| declared.binding == method || declared.default == Some(method))?;
        Some(DeclaredMethod::new(declaring.binding, declaration))
    }

    pub(in crate::types::instantiation) fn supertraits(
        &self,
        trait_binding: BindingId,
    ) -> &'p [Bound] {
        let declaring = self.declaring(trait_binding);
        declaring.map_or(&[], |declaring| &declaring.supertraits)
    }

    pub(in crate::types::instantiation) fn boxed_methods(
        &self,
        selected: &AppliedImpl<'p>,
    ) -> Vec<Instance> {
        let Some(declaring) = selected.declaring() else {
            return selected.only_method().into_iter().collect();
        };
        let methods = declaring.methods.iter();
        methods
            .filter(|method| self.is_callable_when_boxed(method))
            .filter_map(|method| selected.compiled(method))
            .collect()
    }

    fn is_callable_when_boxed(&self, method: &TypedTraitMethod) -> bool {
        let Some(definition) = self.definitions.definition(method.declaration()) else {
            return false;
        };
        let Type::Function(_, parameters, result) = &definition.scheme.body else {
            return false;
        };
        let mut besides_receiver = parameters.iter().skip(1).chain([result.as_ref()]);
        let generics = &definition.scheme.params;
        !besides_receiver.any(|ty| generics.iter().any(|param| ty.mentions(param.id)))
    }

    fn declaring(&self, trait_binding: BindingId) -> Option<&'p TypedTrait> {
        let mut traits = self.program.declarations.traits().definitions().iter();
        traits.find(|declared| declared.binding == trait_binding)
    }
}
