use rustc_hash::FxHashMap;

use super::display::TypeDisplay;
use super::parameter_borrows::ParameterBorrows;
use super::ty::Type;
use super::typed::TypedProgram;
use crate::core::BindingId;

pub struct TypeTextBorrows {
    passed_parameters: FxHashMap<BindingId, Vec<Type>>,
}

impl TypeTextBorrows {
    pub fn of(after_ownership: &TypedProgram) -> Self {
        let definitions = after_ownership
            .modules
            .iter()
            .flat_map(|module| &module.definitions);
        let passed_parameters = definitions
            .filter_map(|definition| match &definition.scheme.body {
                Type::Function(_, parameters, _) => Some((definition.binding, parameters.clone())),
                _ => None,
            })
            .collect();
        Self { passed_parameters }
    }

    pub fn show_in(&self, program: &mut TypedProgram) {
        let display = TypeDisplay::of_declarations(
            &program.bindings,
            &program.generics,
            &program.declarations,
        );
        let borrows = ParameterBorrows::new(display, &self.passed_parameters);
        program
            .type_texts
            .show_parameter_borrows(&mut program.modules, &borrows);
    }
}
