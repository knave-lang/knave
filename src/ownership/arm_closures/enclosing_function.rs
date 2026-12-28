use crate::core::BindingId;
use crate::types::{
    DefinitionTable, SchemeBindings, Type, TypedDefinition, TypedProgram, TypedTraitMethod,
};

pub struct EnclosingFunction<'d> {
    binding: BindingId,
    implemented: Option<ImplementedMethod<'d>>,
}

struct ImplementedMethod<'d> {
    declaration: &'d TypedDefinition,
    implementor: Option<Type>,
}

impl<'d> EnclosingFunction<'d> {
    pub fn new(definitions: &DefinitionTable<'d>, program: &TypedProgram, body: BindingId) -> Self {
        Self {
            binding: body,
            implemented: Self::method_implemented_by(program, body)
                .and_then(|method| definitions.definition(method))
                .zip(definitions.definition(body))
                .map(|(declaration, body)| ImplementedMethod::new(declaration, body)),
        }
    }

    fn method_implemented_by(program: &TypedProgram, body: BindingId) -> Option<BindingId> {
        Self::method_with_default(program, body)
            .or_else(|| Self::method_of_implementation(program, body))
            .map(|method| method.binding)
    }

    fn method_with_default(program: &TypedProgram, body: BindingId) -> Option<&TypedTraitMethod> {
        (program.declarations.traits().definitions().iter())
            .flat_map(|definition| &definition.methods)
            .find(|method| method.default == Some(body))
    }

    fn method_of_implementation(
        program: &TypedProgram,
        body: BindingId,
    ) -> Option<&TypedTraitMethod> {
        let implementation = (program.declarations.traits().impls().iter())
            .find(|implementation| implementation.implements_with(body))?;
        let name = program.bindings.get(body).name();
        program.declared_trait_method(implementation.trait_binding, name)
    }

    pub fn is_reached_by(&self, function: BindingId, instantiated: &Type) -> bool {
        function == self.binding
            || (self.implemented.as_ref())
                .is_some_and(|method| method.is_reached_by(function, instantiated))
    }
}

impl<'d> ImplementedMethod<'d> {
    fn new(declaration: &'d TypedDefinition, body: &TypedDefinition) -> Self {
        Self {
            declaration,
            implementor: Self::implementor_in(declaration, &body.scheme.body),
        }
    }

    fn is_reached_by(&self, function: BindingId, instantiated: &Type) -> bool {
        function == self.declaration.binding
            && Self::implementor_in(self.declaration, instantiated) == self.implementor
    }

    fn implementor_in(declaration: &TypedDefinition, instantiated: &Type) -> Option<Type> {
        let implementor = declaration.scheme.params.first()?;
        (SchemeBindings::new(&declaration.scheme).of_parameter(instantiated, implementor.id))
            .map(|implementor| implementor.without_written_lifetimes())
    }
}
