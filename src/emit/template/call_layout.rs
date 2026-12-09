use super::judged_templates::JudgedTemplates;
use crate::core::{DeferredArguments, RustTemplate};

#[derive(Clone, Default)]
pub struct TemplateCallLayout {
    binds_arguments: bool,
    deferred: DeferredArguments,
}

impl TemplateCallLayout {
    const CALLEE_CHILDREN: usize = 1;
    const NO_PLACES: &'static [bool] = &[];

    pub fn of(template: &RustTemplate, judged: &JudgedTemplates) -> Self {
        Self {
            binds_arguments: template
                .texts()
                .any(|text| judged.template(text).binds_arguments(Self::NO_PLACES)),
            deferred: DeferredArguments::of(template),
        }
    }

    pub fn binds_arguments(&self) -> bool {
        self.binds_arguments
    }

    pub fn defers_child(&self, child: usize) -> bool {
        child
            .checked_sub(Self::CALLEE_CHILDREN)
            .is_some_and(|argument| self.deferred.defers(argument))
    }
}
