pub use self::called_text::CalledText;
use self::enclosed_arguments::EnclosedArguments;
use super::Template;
use super::judged_templates::JudgedTemplates;
use crate::core::{DeferredArguments, RustTemplate};

mod called_text;
mod enclosed_arguments;
mod text_ahead;

#[derive(Clone, Default)]
pub struct TemplateCallLayout {
    binds_arguments: bool,
    deferred: DeferredArguments,
    enclosed: EnclosedArguments,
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
            enclosed: EnclosedArguments::of_pieces(texts.iter().map(|text| text.parsed.pieces())),
        }
    }

    pub fn binds_arguments(&self) -> bool {
        self.binds_arguments
    }

    pub fn encloses_argument(&self, argument: usize) -> bool {
        self.enclosed.encloses(argument)
    }

    pub fn encloses_arguments(&self) -> bool {
        !self.enclosed.are_empty()
    }

    pub fn names_argument(&self, argument: usize) -> bool {
        self.enclosed.names(argument)
    }

    pub fn defers_child(&self, child: usize) -> bool {
        child
            .checked_sub(Self::CALLEE_CHILDREN)
            .is_some_and(|argument| self.defers_argument(argument))
    }

    pub fn defers_argument(&self, argument: usize) -> bool {
        self.deferred.defers(argument)
    }
}
