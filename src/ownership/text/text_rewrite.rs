use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::TextDecisions;
use super::lent_text_parameters::LentTextParameters;
use super::viewed_literal_arguments::ViewedLiteralArguments;
use crate::core::BindingId;
use crate::types::{
    Type, TypedBinder, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct TextRewrite {
    viewed: FxHashSet<BindingId>,
}

impl TextRewrite {
    pub fn of(program: &TypedProgram) -> Self {
        let lent = LentTextParameters::of(program);
        let viewed = if lent.is_empty() {
            FxHashSet::default()
        } else {
            TextDecisions::of(program).viewed_parameters(&lent)
        };
        Self { viewed }
    }

    pub fn apply(&self, program: &mut TypedProgram) {
        if self.viewed.is_empty() {
            return;
        }
        let arguments = ViewedLiteralArguments::new(self.viewed_positions(program));
        let definitions = (program.modules.iter_mut()).flat_map(|module| &mut module.definitions);
        for definition in definitions {
            self.rewrite_definition(definition);
            arguments.rewrite(&mut definition.value);
        }
    }

    fn viewed_positions(&self, program: &TypedProgram) -> FxHashMap<BindingId, Vec<usize>> {
        (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| {
                let TypedExprKind::Fn(lambda) = &definition.value.kind else {
                    return None;
                };
                let positions: Vec<usize> = (self.parameter_views(&lambda.params).into_iter())
                    .map(|(position, _)| position)
                    .collect();
                (!positions.is_empty()).then_some((definition.binding, positions))
            })
            .collect()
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
