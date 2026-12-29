use rustc_hash::FxHashMap;

use super::display::TypeDisplay;
use super::ty::Type;
use super::type_text::TypeTexts;
use super::typed::TypedProgram;
use crate::core::BindingId;

pub struct ParameterBorrows {
    passed_parameters: FxHashMap<BindingId, Vec<Type>>,
}

impl ParameterBorrows {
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

    pub fn shown_texts(&self, program: &TypedProgram) -> TypeTexts {
        let display = TypeDisplay::of_declarations(
            &program.bindings,
            &program.generics,
            &program.declarations,
        )
        .outside_messages();
        program
            .type_texts
            .rewritten(|text| text.with_parameter_borrows(&self.passed_parameters, &display))
    }
}
