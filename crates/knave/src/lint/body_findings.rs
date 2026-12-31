use super::discarded_values::DiscardedValues;
use super::effect_free_values::EffectFreeValues;
use super::module_expressions::ModuleExpressions;
use super::single_pass_calls::SinglePassCalls;
use super::spanned_forms::SpannedForms;
use crate::core::CoreModule;
use crate::expand::Program;
use crate::reader::Form;
use crate::source::Span;

pub struct BodyFindings {
    pub discarded_values: Vec<Form>,
    pub single_pass_calls: Vec<Form>,
}

impl BodyFindings {
    const DISCARDED: &'static str = "discarded";

    pub fn of(module: &CoreModule, program: &Program, values: &EffectFreeValues<'_>) -> Self {
        let mut discarded = DiscardedValues::new(values);
        let mut single_pass = SinglePassCalls::new(program.macro_calls.origins.as_ref());
        for visited in ModuleExpressions::of(module) {
            discarded.visit(visited.expr);
            single_pass.visit(visited.expr);
        }
        Self {
            discarded_values: (discarded.dropped_in_every_copy(module).into_iter())
                .map(Self::discarded)
                .collect(),
            single_pass_calls: single_pass
                .into_macro_names()
                .map(|(place, name)| SpannedForms::symbol(&name, place))
                .collect(),
        }
    }

    fn discarded(place: Span) -> Form {
        SpannedForms::symbol(Self::DISCARDED, place)
    }
}
