use std::borrow::Cow;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::TextDecisions;
use super::lent_text_parameters::LentTextParameters;
use super::view_nodes::ViewNodes;
use super::viewed_literal_arguments::ViewedLiteralArguments;
use super::wrapped_text_slots::WrappedTextSlots;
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
            let wrapped = WrappedTextSlots::of(program);
            TextDecisions::of(program).viewed_parameters(&lent, &wrapped)
        };
        let nodes = if viewed.is_empty() {
            ViewNodes::default()
        } else {
            ViewNodes::planned(program)
        };
        Self { viewed, nodes }
    }

    pub fn apply(&self, program: &mut TypedProgram) {
        if self.viewed.is_empty() {
            return;
        }
        let arguments = ViewedLiteralArguments::new(self.viewed_positions(program));
        let types = program.declarations.types();
        let mut placement = self.nodes.placement(&self.viewed, types.text_views());
        let definitions = (program.modules.iter_mut()).flat_map(|module| &mut module.definitions);
        for definition in definitions {
            self.rewrite_definition(definition);
            arguments.rewrite(&mut definition.value);
            placement.place(&mut definition.value);
        }
        placement.register(&mut program.templates.borrows, types.rust_types());
    }

    pub fn viewed_parameter_modes<'m>(
        &self,
        program: &TypedProgram,
        modes: &'m FxHashMap<BindingId, Vec<Type>>,
    ) -> Cow<'m, FxHashMap<BindingId, Vec<Type>>> {
        if self.viewed.is_empty() {
            return Cow::Borrowed(modes);
        }
        let mut viewed_modes = modes.clone();
        for (function, position, view) in self.viewed_signatures(program) {
            if let Some(parameters) = viewed_modes.get_mut(&function) {
                parameters[position] = view.clone();
            }
        }
        Cow::Owned(viewed_modes)
    }

    fn viewed_signatures<'p>(
        &'p self,
        program: &'p TypedProgram,
    ) -> impl Iterator<Item = (BindingId, usize, &'p Type)> {
        (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some((definition.binding, lambda)),
                _ => None,
            })
            .flat_map(|(function, lambda)| {
                (lambda.params.iter().enumerate())
                    .filter(|(_, parameter)| self.viewed.contains(&parameter.binding))
                    .map(move |(position, parameter)| (function, position, &parameter.ty))
            })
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
