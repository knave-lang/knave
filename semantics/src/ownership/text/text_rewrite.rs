use rustc_hash::{FxHashMap, FxHashSet};

use super::TextDecisions;
use super::lent_text_parameters::LentTextParameters;
use super::parameters::settled_parameters::SettledParameters;
use super::refusals::mismatched_layers::MismatchedLayers;
use super::text_position::TextPositions;
use super::view_nodes::ViewNodes;
use super::viewed_literal_arguments::ViewedLiteralArguments;
use super::wrapped_text_slots::WrappedTextSlots;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::types::{Type, TypedBinder, TypedDefinition, TypedExprKind, TypedModule, TypedProgram};

pub struct TextRewrite {
    parameters: SettledParameters,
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
        let nodes = ViewNodes::planned(program);
        Self {
            parameters: SettledParameters::new(viewed, &lent),
            nodes,
        }
    }

    pub fn apply(&self, program: &mut TypedProgram) -> Result<(), Diagnostics> {
        self.pass_literals(program);
        let retyped = TextDecisions::retype(program, &self.parameters);
        self.place_views(program);
        retyped?;
        MismatchedLayers::of(program).check().into_result(())
    }

    fn pass_literals(&self, program: &mut TypedProgram) {
        if self.parameters.viewed().is_empty() {
            return;
        }
        let arguments = ViewedLiteralArguments::new(self.viewed_positions(program));
        for definition in Self::definitions_mut(&mut program.modules) {
            arguments.rewrite(&mut definition.value);
        }
    }

    fn place_views(&self, program: &mut TypedProgram) {
        let types = program.declarations.types();
        let mut placement = self
            .nodes
            .placement(self.parameters.viewed(), types.text_views());
        for definition in Self::definitions_mut(&mut program.modules) {
            placement.place_in(definition);
        }
        placement.register(&mut program.templates.borrows, types.rust_types());
    }

    fn definitions_mut(modules: &mut [TypedModule]) -> impl Iterator<Item = &mut TypedDefinition> {
        modules
            .iter_mut()
            .flat_map(|module| &mut module.definitions)
    }

    pub fn viewed_parameter_modes(
        &self,
        program: &TypedProgram,
        modes: &FxHashMap<BindingId, Vec<Type>>,
    ) -> FxHashMap<BindingId, Vec<Type>> {
        let mut viewed_modes = modes.clone();
        for (function, position, view) in self.viewed_signatures(program) {
            if let Some(parameters) = viewed_modes.get_mut(&function) {
                parameters[position] = view.clone();
            }
        }
        viewed_modes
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
                    .filter(|(_, parameter)| TextPositions::holds_text(&parameter.ty))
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

    fn parameter_views(&self, parameters: &[TypedBinder]) -> Vec<(usize, Type)> {
        (parameters.iter().enumerate())
            .filter(|(_, parameter)| self.parameters.views(parameter.binding))
            .filter_map(|(position, parameter)| {
                Some((position, LentTextParameters::view_of(&parameter.ty)?))
            })
            .collect()
    }
}
