use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::TextDecisions;
use super::lent_text_parameters::LentTextParameters;
use super::view_nodes::ViewNodes;
use crate::core::BindingId;
use crate::types::{
    Type, TypedBinder, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct TextRewrite {
    viewed: FxHashSet<BindingId>,
    nodes: ViewNodes,
}

impl TextRewrite {
    pub fn of(program: &TypedProgram) -> Self {
        let lent = LentTextParameters::of(program);
        let viewed = if lent.is_empty() {
            FxHashSet::default()
        } else {
            TextDecisions::of(program).viewed_parameters(&lent)
        };
        let nodes = if viewed.is_empty() {
            ViewNodes::default()
        } else {
            ViewNodes::planned(program, &viewed)
        };
        Self { viewed, nodes }
    }

    pub fn apply(&self, program: &mut TypedProgram) {
        if self.viewed.is_empty() {
            return;
        }
        let rust_types = program.declarations.types().rust_types();
        (self.nodes).register(&mut program.template_borrows, rust_types);
        let definitions = (program.modules.iter_mut()).flat_map(|module| &mut module.definitions);
        for definition in definitions {
            self.rewrite_definition(definition);
            self.nodes.place(&mut definition.value);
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
            .filter_map(|(position, parameter)| {
                Some((position, LentTextParameters::view_of(&parameter.ty)?))
            })
            .collect()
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
