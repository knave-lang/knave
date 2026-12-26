use super::Template;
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
        let texts: Vec<Template> = template.texts().map(|text| judged.template(text)).collect();
        Self {
            binds_arguments: texts
                .iter()
                .any(|text| text.binds_arguments(Self::NO_PLACES)),
            deferred: DeferredArguments::of_pieces(texts.iter().map(|text| text.parsed.pieces())),
        }
    }

    pub fn binds_arguments(&self) -> bool {
        self.binds_arguments
    }

    pub fn runs_each_argument_once(&self) -> bool {
        self.deferred.is_empty()
    }

    pub fn defers_argument(&self, argument: usize) -> bool {
        self.deferred.defers(argument)
    }

    pub fn defers_child(&self, child: usize) -> bool {
        child
            .checked_sub(Self::CALLEE_CHILDREN)
            .is_some_and(|argument| self.defers_argument(argument))
    }
}
