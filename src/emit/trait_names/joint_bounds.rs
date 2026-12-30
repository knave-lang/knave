use knave_expand::rust_prelude::RustPrelude;

use crate::core::BindingId;
use crate::emit::declared_traits::DeclaredTraits;
use crate::types::{Bound, TypedDefinition, TypedProgram};

pub(super) struct JointBounds<'m, 'p> {
    program: &'p TypedProgram,
    declared: &'m DeclaredTraits<'p>,
    of_parameters: Vec<&'p [Bound]>,
}

impl<'m, 'p> JointBounds<'m, 'p> {
    pub fn new(
        program: &'p TypedProgram,
        declared: &'m DeclaredTraits<'p>,
        bodies: &[&'p TypedDefinition],
    ) -> Self {
        let of_bodies = bodies.iter().flat_map(|body| &body.scheme.params);
        let impls = program.declarations.traits().impls().iter();
        let of_parameters = (of_bodies
            .chain(impls.flat_map(|implementation| &implementation.params)))
        .map(|parameter| parameter.bounds.as_slice())
        .filter(|bounds| bounds.len() > 1)
        .collect();
        Self {
            program,
            declared,
            of_parameters,
        }
    }

    pub fn may_bring_the_method_beside(&self, rust_name: &str, trait_binding: BindingId) -> bool {
        self.bring_a_trait_beside(trait_binding, &|binding| {
            self.may_have_the_method(binding, rust_name)
        })
    }

    pub fn bring_a_trait_beside(
        &self,
        trait_binding: BindingId,
        is_wanted: &dyn Fn(BindingId) -> bool,
    ) -> bool {
        let definitions = self.program.declarations.traits().definitions().iter();
        let mut of_objects = definitions.map(|definition| [Bound::plain(definition.binding)]);
        (self.of_parameters.iter()).any(|bounds| self.bring_both(bounds, trait_binding, is_wanted))
            || of_objects.any(|bounds| self.bring_both(&bounds, trait_binding, is_wanted))
    }

    fn bring_both(
        &self,
        bounds: &[Bound],
        trait_binding: BindingId,
        is_wanted: &dyn Fn(BindingId) -> bool,
    ) -> bool {
        self.bring(bounds, &|bound| bound.binding == trait_binding)
            && self.bring(bounds, &|bound| {
                bound.binding != trait_binding && is_wanted(bound.binding)
            })
    }

    fn bring(&self, bounds: &[Bound], wanted: &dyn Fn(&Bound) -> bool) -> bool {
        let table = self.program.declarations.traits().table();
        bounds.iter().any(|bound| table.brings(bound, wanted))
    }

    fn may_have_the_method(&self, binding: BindingId, rust_name: &str) -> bool {
        let inclusions = self.program.declarations.traits().table().inclusions();
        let binding = inclusions.innermost(binding);
        (self.declared.with_receiver_method(rust_name)).contains(&binding)
            || self.has_methods_that_the_compiler_does_not_know(binding)
    }

    fn has_methods_that_the_compiler_does_not_know(&self, binding: BindingId) -> bool {
        let traits = self.program.declarations.traits();
        (traits.rust_paths().written(binding)).is_some_and(|path| {
            !Self::is_in_the_rust_prelude(path) && !traits.methods().defines_any(binding)
        })
    }

    fn is_in_the_rust_prelude(path: &str) -> bool {
        let name = path.rsplit("::").next().unwrap_or(path);
        RustPrelude::trait_path(name).is_some_and(|full| path == name || path == full)
    }
}
