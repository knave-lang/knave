mod changed_places;
mod early_ends;
mod lent_places;
mod moved_captures;
mod operand_clashes;
mod passed_functions;
mod plain_forms;
mod searched_function;
mod straight_path;
mod tail_call_clashes;

use rustc_hash::FxHashSet;

use self::lent_places::LentPlaces;
use self::moved_captures::MovedCaptures;
use self::operand_clashes::OperandClashes;
use self::passed_functions::PassedFunctions;
use self::plain_forms::PlainForms;
use self::searched_function::SearchedFunction;
use self::straight_path::StraightPath;
use self::tail_call_clashes::TailCallClashes;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::{ProgramDefinitions, TypedDefinition, TypedProgram};

pub struct ClosureClashes<'s, 'p> {
    program: &'p TypedProgram,
    places: &'s LentPlaces<'p>,
    forms: PlainForms<'s, 'p>,
}

impl<'p> ClosureClashes<'_, 'p> {
    pub fn in_program(program: &'p TypedProgram) -> Diagnostics {
        let makers: FxHashSet<BindingId> = (program.closure_types.iter())
            .map(|closure| closure.definition)
            .collect();
        if makers.is_empty() {
            return Diagnostics::default();
        }
        let unreached = &program.ownership.reach.unreached;
        let places = LentPlaces::new(program);
        let clashes = ClosureClashes {
            program,
            places: &places,
            forms: PlainForms::new(program, &places),
        };
        ProgramDefinitions::new(program)
            .judged_of_user()
            .filter(|definition| makers.contains(&definition.binding))
            .filter(|definition| !unreached.include(definition.binding))
            .flat_map(|definition| clashes.in_definition(definition))
            .collect()
    }

    fn in_definition(&self, definition: &'p TypedDefinition) -> Vec<Diagnostic> {
        let Some((_, lambda)) = definition.with_lambda() else {
            return Vec::new();
        };
        let locals: Vec<_> = lambda.body.let_bindings().collect();
        let searched = SearchedFunction {
            program: self.program,
            places: self.places,
            forms: &self.forms,
            binding: definition.binding,
            lambda,
            path: StraightPath::through_block(&lambda.body),
            binders: (locals.iter().map(|(binder, _)| *binder))
                .chain(&lambda.params)
                .collect(),
            named: (locals.iter())
                .filter_map(|(binder, value)| Some((binder.binding, value.lambda_value()?)))
                .collect(),
        };
        let (operands, moved) = (OperandClashes(&searched), MovedCaptures(&searched));
        let mut found = PassedFunctions::new(&searched).found();
        found.extend(TailCallClashes(&searched).found());
        found.extend((searched.path.values.iter()).flat_map(|value| operands.at(value)));
        found.extend((searched.path.blocks.iter()).flat_map(|block| moved.in_block(block)));
        if !found.is_empty() && !self.forms.include_block(&lambda.body) {
            found.clear();
        }
        found
    }
}
