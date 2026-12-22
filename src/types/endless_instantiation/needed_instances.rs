use super::{
    DeclaredMethod, Implementations, Instance, Need, NeedTarget, RequiredInstances, TemplateBounds,
};
use crate::core::{BindingId, RustTemplate};
use crate::source::Span;
use crate::types::ty::Type;
use crate::types::typed::{TypedDefinition, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct NeededInstance {
    pub(super) instance: Instance,
    pub(super) site: Span,
}

pub(super) struct NeededInstances<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
}

impl<'p> NeededInstances<'p> {
    pub(super) fn new(program: &'p TypedProgram, implementations: &'p Implementations<'p>) -> Self {
        Self {
            program,
            implementations,
        }
    }

    pub(super) fn definition(&self, instance: &Instance) -> Option<&'p TypedDefinition> {
        self.implementations.definition(instance.definition())
    }

    pub(super) fn by(&self, need: &Need) -> Vec<NeededInstance> {
        match &need.target {
            NeedTarget::Definition(binding) => self.of_definition(*binding, need),
            NeedTarget::Template(template) => self.of_template(template, need),
            NeedTarget::Trait(binding) => {
                let boxed = self.unboxed(&need.ty);
                Self::at(need.site, self.required().of_object(*binding, boxed))
            }
        }
    }

    fn of_definition(&self, binding: BindingId, need: &Need) -> Vec<NeededInstance> {
        let Some(definition) = self.implementations.definition(binding) else {
            return Vec::new();
        };
        if let Some(method) = self.implementations.declared_method(binding) {
            return Self::at(need.site, self.of_method(&method, definition, &need.ty));
        }
        match &definition.value.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => self.of_template(template, need),
            _ => Self::at(need.site, vec![Instance::of(definition, &need.ty)]),
        }
    }

    fn of_method(
        &self,
        method: &DeclaredMethod<'_>,
        definition: &TypedDefinition,
        called: &Type,
    ) -> Vec<Instance> {
        let Some(implementor) = method.implementor(definition, called) else {
            return Vec::new();
        };
        let trait_binding = method.trait_binding;
        match self.implementations.selected(trait_binding, &implementor) {
            Some(selected) => {
                let compiled = selected.compiled(method.declaration);
                compiled.into_iter().collect()
            }
            None => self.required().of_trait(trait_binding, &implementor),
        }
    }

    fn of_template(&self, template: &RustTemplate, need: &Need) -> Vec<NeededInstance> {
        let Some(bounds) = TemplateBounds::of(template) else {
            return Vec::new();
        };
        let met = bounds.met_by(need.ty.parameters().unwrap_or_default());
        met.iter()
            .flat_map(|bound| {
                let required = self.required();
                let instances = required.of_trait(bound.trait_binding, &bound.implementor);
                Self::at(need.site_of_argument(bound.position), instances)
            })
            .collect()
    }

    fn required(&self) -> RequiredInstances<'p> {
        RequiredInstances::new(self.program, self.implementations)
    }

    fn at(site: Span, instances: Vec<Instance>) -> Vec<NeededInstance> {
        let needed = instances.into_iter();
        needed
            .map(|instance| NeededInstance { instance, site })
            .collect()
    }

    fn unboxed<'t>(&self, boxed: &'t Type) -> &'t Type {
        match boxed {
            Type::Named(_, arguments) if self.program.is_box(boxed) => &arguments[0],
            _ => boxed,
        }
    }
}
