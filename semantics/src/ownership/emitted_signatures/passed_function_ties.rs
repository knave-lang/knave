use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{
    LifetimeTies, Parameterized, ProgramDefinitions, TemplateTies, Type, TypedDefinition,
    TypedProgram,
};

pub struct PassedFunctionTies<'p> {
    program: &'p TypedProgram,
    functions: OnceCell<FxHashSet<BindingId>>,
}

impl<'p> PassedFunctionTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            functions: OnceCell::new(),
        }
    }

    pub fn of(&self, function: BindingId, ty: &Type) -> Option<TemplateTies> {
        let Type::Function(_, parameters, result) = ty else {
            return None;
        };
        (self.functions())
            .contains(&function)
            .then(|| TemplateTies::new(&LifetimeTies::lent_positions(parameters, result), &[]))
    }

    fn functions(&self) -> &FxHashSet<BindingId> {
        self.functions.get_or_init(|| {
            (ProgramDefinitions::new(self.program).judged_of_user())
                .filter_map(TypedDefinition::with_lambda)
                .flat_map(|(_, lambda)| lambda.parameter_bindings())
                .collect()
        })
    }
}
