use std::rc::Rc;

use crate::emit::called_templates::CalledTemplates;
use crate::emit::template::call_layout::CalledText;
use crate::emit::template_call_layouts::TemplateCallLayouts;
use crate::types::{PassedCall, TypedExpr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgumentRun {
    Once,
    Repeated,
    Deferred,
    Skippable,
}

#[derive(Clone, Copy)]
pub struct CallRuns<'p> {
    layouts: TemplateCallLayouts<'p>,
    templates: CalledTemplates<'p>,
}

impl<'p> CallRuns<'p> {
    pub fn new(layouts: TemplateCallLayouts<'p>, templates: CalledTemplates<'p>) -> Self {
        Self { layouts, templates }
    }

    pub fn of_arguments(self, expr: &TypedExpr, call: PassedCall<'_>) -> Vec<ArgumentRun> {
        let layout = self.layouts.layout_of(expr);
        let text = self.called_text(call.callee);
        (0..call.arguments.len())
            .map(|position| {
                let is_evaluated = (text.as_ref())
                    .is_none_or(|text| text.always_evaluates(position, call.arguments));
                match (layout.defers_argument(position), is_evaluated) {
                    (false, true) => ArgumentRun::Once,
                    (true, true) => ArgumentRun::Repeated,
                    (true, false) => ArgumentRun::Deferred,
                    (false, false) => ArgumentRun::Skippable,
                }
            })
            .collect()
    }

    pub fn always_leave(self, call: PassedCall<'_>) -> bool {
        (self.called_text(call.callee)).is_some_and(|text| text.always_leaves())
    }

    fn called_text(self, callee: &TypedExpr) -> Option<Rc<CalledText>> {
        let template = self.templates.of(callee)?;
        Some(self.layouts.called_text(&template.template))
    }
}
