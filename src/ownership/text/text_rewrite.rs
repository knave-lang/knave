use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::TextDecisions;
use crate::core::{BindingId, PrimitiveType};
use crate::types::{
    Type, TypedBinder, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct TextRewrite {
    viewed: FxHashSet<BindingId>,
}

impl TextRewrite {
    pub fn of(program: &TypedProgram) -> Self {
        let viewed = if Self::lends_text_to_a_function(program) {
            TextDecisions::of(program).viewed_parameters()
        } else {
            FxHashSet::default()
        };
        Self { viewed }
    }

    fn lends_text_to_a_function(program: &TypedProgram) -> bool {
        (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(lambda),
                _ => None,
            })
            .flat_map(|lambda| &lambda.params)
            .any(|parameter| Self::view_of(&parameter.ty).is_some())
    }

    pub fn apply(&self, program: &mut TypedProgram) {
        let definitions = (program.modules.iter_mut()).flat_map(|module| &mut module.definitions);
        for definition in definitions {
            self.rewrite_definition(definition);
        }
    }

    fn rewrite_definition(&self, definition: &mut TypedDefinition) {
        let TypedExprKind::Fn(lambda) = &mut definition.value.kind else {
            return;
        };
        let lambda = Rc::make_mut(lambda);
        let views = self.parameter_views(&lambda.params);
        if views.is_empty() {
            return;
        }
        for (position, view) in &views {
            lambda.params[*position].ty = view.clone();
        }
        let reads = (views.iter())
            .map(|(position, view)| (lambda.params[*position].binding, view.clone()))
            .collect();
        ViewedReads { reads }.rewrite(&mut definition.value);
    }

    fn parameter_views(&self, parameters: &[TypedBinder]) -> Vec<(usize, Type)> {
        (parameters.iter().enumerate())
            .filter(|(_, parameter)| self.viewed.contains(&parameter.binding))
            .filter_map(|(position, parameter)| Some((position, Self::view_of(&parameter.ty)?)))
            .collect()
    }

    fn view_of(lent: &Type) -> Option<Type> {
        let Type::Ref(lifetime, inner) = lent else {
            return None;
        };
        (**inner == Type::Primitive(PrimitiveType::String))
            .then(|| Type::Ref(*lifetime, Box::new(Type::Primitive(PrimitiveType::Str))))
    }
}

struct ViewedReads {
    reads: FxHashMap<BindingId, Type>,
}

impl ViewedReads {
    fn rewrite(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = &expr.kind
            && let Some(view) = self.reads.get(binding)
        {
            expr.ty = view.clone();
        }
        for child in expr.children_mut() {
            self.rewrite(child);
        }
    }
}
