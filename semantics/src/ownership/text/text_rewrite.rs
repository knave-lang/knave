use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::TextDecisions;
use super::lent_text_parameters::LentTextParameters;
use super::parameters::settled_parameters::SettledParameters;
use super::refusals::mismatched_layers::MismatchedLayers;
use super::text_position::TextPositions;
use super::text_program::rewritten_functions::RewrittenFunctions;
use super::view_nodes::ViewNodes;
use super::viewed_literal_arguments::ViewedLiteralArguments;
use super::wrapped_text_slots::WrappedTextSlots;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::types::{Type, TypedBinder, TypedDefinition, TypedExprKind, TypedModule, TypedProgram};

pub struct TextRewrite {
    functions: Rc<RewrittenFunctions>,
    parameters: SettledParameters,
    nodes: ViewNodes,
}

impl TextRewrite {
    pub fn of(program: &TypedProgram) -> Self {
        let functions = Rc::new(RewrittenFunctions::of(program));
        let lent = LentTextParameters::of(program);
        let viewed = if lent.is_empty() {
            FxHashSet::default()
        } else {
            let wrapped = WrappedTextSlots::of(program);
            TextDecisions::among(program, &functions).viewed_parameters(&lent, &wrapped)
        };
        let nodes = ViewNodes::planned(program, &functions);
        Self {
            functions,
            parameters: SettledParameters::new(viewed, &lent),
            nodes,
        }
    }

    pub fn apply(&self, program: &mut TypedProgram) -> Result<(), Diagnostics> {
        self.pass_literals(program);
        let retyped = TextDecisions::retype(program, &self.parameters, &self.functions);
        self.place_views(program);
        retyped?;
        self.pass_decided_literals(program);
        MismatchedLayers::of(program, &self.functions)
            .check()
            .into_result(())
    }

    fn pass_literals(&self, program: &mut TypedProgram) {
        if self.parameters.viewed().is_empty() {
            return;
        }
        let viewed = Self::positions(program, |parameter| {
            self.parameters.views(parameter.binding)
        });
        self.pass_literals_at(viewed, program);
    }

    fn pass_decided_literals(&self, program: &mut TypedProgram) {
        let viewed = Self::positions(program, |parameter| parameter.ty == Type::str_ref());
        self.pass_literals_at(viewed, program);
    }

    fn pass_literals_at(
        &self,
        viewed: FxHashMap<BindingId, Vec<usize>>,
        program: &mut TypedProgram,
    ) {
        let arguments = ViewedLiteralArguments::new(viewed);
        for definition in self.rewritten_definitions_mut(&mut program.modules) {
            arguments.rewrite(&mut definition.value);
        }
    }

    fn place_views(&self, program: &mut TypedProgram) {
        let types = program.declarations.types();
        let mut placement = self
            .nodes
            .placement(self.parameters.viewed(), types.text_views());
        for definition in self.rewritten_definitions_mut(&mut program.modules) {
            placement.place_in(definition);
        }
        placement.register(&mut program.templates.borrows, types.rust_types());
    }

    fn rewritten_definitions_mut<'m>(
        &'m self,
        modules: &'m mut [TypedModule],
    ) -> impl Iterator<Item = &'m mut TypedDefinition> {
        (modules.iter_mut())
            .flat_map(|module| &mut module.definitions)
            .filter(|definition| self.functions.include(definition))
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

    fn positions(
        program: &TypedProgram,
        is_viewed: impl Fn(&TypedBinder) -> bool,
    ) -> FxHashMap<BindingId, Vec<usize>> {
        (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some((definition.binding, lambda)),
                _ => None,
            })
            .map(|(function, lambda)| {
                let positions: Vec<usize> = (lambda.params.iter().enumerate())
                    .filter(|(_, parameter)| is_viewed(parameter))
                    .map(|(position, _)| position)
                    .collect();
                (function, positions)
            })
            .filter(|(_, positions)| !positions.is_empty())
            .collect()
    }
}
