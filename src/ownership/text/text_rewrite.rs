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
        Self {
            viewed: TextDecisions::of(program).viewed_parameters(),
        }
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
            let parameter = &mut lambda.params[*position];
            parameter.ty = view.clone();
            ViewedSignature::new(*position, view).rewrite(&mut definition.value.ty);
            ViewedSignature::new(*position, view).rewrite(&mut definition.scheme.body);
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

struct ViewedSignature<'v> {
    position: usize,
    view: &'v Type,
}

impl<'v> ViewedSignature<'v> {
    fn new(position: usize, view: &'v Type) -> Self {
        Self { position, view }
    }

    fn rewrite(&self, signature: &mut Type) {
        if let Type::Function(_, parameters, _) = signature {
            parameters[self.position] = self.view.clone();
        }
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
