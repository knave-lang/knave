use super::discarded_values::DiscardedValues;
use super::effect_free_values::EffectFreeValues;
use super::module_expressions::ModuleExpressions;
use super::spanned_forms::SpannedForms;
use crate::core::CoreModule;
use crate::reader::Form;
use crate::source::Span;

pub struct BodyFindings {
    pub discarded_values: Vec<Form>,
}

impl BodyFindings {
    const DISCARDED: &'static str = "discarded";

    pub fn of(module: &CoreModule, values: &EffectFreeValues<'_>) -> Self {
        let mut discarded = DiscardedValues::new(values);
        for expr in ModuleExpressions::of(module) {
            discarded.visit(expr);
        }
        Self {
            discarded_values: (discarded.dropped_in_every_copy(module).into_iter())
                .map(Self::discarded)
                .collect(),
        }
    }

    fn discarded(place: Span) -> Form {
        SpannedForms::symbol(Self::DISCARDED, place)
    }
}
