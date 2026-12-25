use std::rc::Rc;

use crate::core::{BindingId, ExprKind, Leaf, RustTemplate, TypeExprKind};
use crate::expand::Program;

#[derive(Clone)]
pub struct PreludeMap {
    binding: BindingId,
    key_traits: Rc<[BindingId]>,
}

impl PreludeMap {
    pub fn built_by(binding: BindingId, conversion: BindingId, program: &Program) -> Self {
        let value = (program.pending_definitions)
            .value_of(&program.modules, conversion)
            .expect("the prelude defines the conversion into the map");
        let ExprKind::Leaf(Leaf::Rust(template)) = value.kind() else {
            panic!("the prelude writes the conversion into the map as a template");
        };
        Self {
            binding,
            key_traits: Self::first_parameter_traits(template),
        }
    }

    #[cfg(test)]
    pub(in crate::types) fn with_any_key(binding: BindingId) -> Self {
        Self {
            binding,
            key_traits: Rc::new([]),
        }
    }

    fn first_parameter_traits(template: &RustTemplate) -> Rc<[BindingId]> {
        let TypeExprKind::Where(parameters, _) = template.type_expr.kind() else {
            panic!("the conversion into the map is generic in its key");
        };
        let key = parameters.first().expect("a where names a parameter");
        key.bounds.iter().map(|bound| bound.binding).collect()
    }

    pub fn binding(&self) -> BindingId {
        self.binding
    }

    pub fn key_traits(&self) -> Rc<[BindingId]> {
        Rc::clone(&self.key_traits)
    }
}
