use super::joint_bounds::JointBounds;
use crate::core::BindingId;
use crate::emit::rust_prelude_methods::RustPreludeMethods;
use crate::emit::trait_method::TraitMethod;
use crate::emit::trait_scopes::TraitScopes;
use crate::types::{ReceiverKind, RustDefinedTypes, TypedDefinition, TypedProgram, TypedTrait};

pub(super) struct MistakableMethods<'m, 'p> {
    program: &'p TypedProgram,
    scopes: &'m TraitScopes<'p>,
    bounds: JointBounds<'m, 'p>,
}

impl<'m, 'p> MistakableMethods<'m, 'p> {
    pub fn new(
        program: &'p TypedProgram,
        scopes: &'m TraitScopes<'p>,
        bodies: &[&'p TypedDefinition],
    ) -> Self {
        Self {
            program,
            scopes,
            bounds: JointBounds::new(program, scopes.declared(), bodies),
        }
    }

    pub fn all(&self) -> Vec<(&'p TypedTrait, BindingId)> {
        let definitions = self.program.declarations.traits().definitions().iter();
        definitions
            .flat_map(|definition| {
                (definition.methods.iter())
                    .filter(|method| method.receiver == Some(ReceiverKind::Mutable))
                    .map(move |method| (definition, method.binding))
            })
            .filter(|(definition, method)| self.include(definition.binding, *method))
            .collect()
    }

    fn include(&self, trait_binding: BindingId, method: BindingId) -> bool {
        let method = TraitMethod::of(self.program, method).expect("a trait declares its method");
        let rust_name = method.rust_name();
        self.is_implemented_for_a_rust_type(trait_binding)
            || RustPreludeMethods::include(rust_name)
            || (self.scopes).hold_the_method_in_another_trait(rust_name, trait_binding)
            || (self.bounds).may_bring_the_method_beside(rust_name, trait_binding)
    }

    fn is_implemented_for_a_rust_type(&self, trait_binding: BindingId) -> bool {
        let rust_types = RustDefinedTypes::new(self.program.declarations.types().rust_types());
        (self.program.declarations.traits().impls().iter())
            .filter(|implementation| implementation.trait_binding == trait_binding)
            .any(|implementation| rust_types.include(&implementation.implementor))
    }
}
