pub use self::called_text::CalledText;
pub use self::enclosed_arguments::EnclosedArguments;
use super::Template;
use super::judged_templates::JudgedTemplates;
use crate::core::{DeferredArguments, RustTemplate};
use crate::emit::receiver_role::ReceiverRole;

mod called_text;
mod enclosed_arguments;
mod text_ahead;

#[derive(Clone, Default)]
pub struct TemplateCallLayout {
    binds_arguments: bool,
    deferred: DeferredArguments,
    enclosed: EnclosedArguments,
    method_receiver: Option<usize>,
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
            method_receiver: (texts.iter())
                .find_map(|text| ReceiverRole::of(&text.parsed).method_receiver()),
        }
    }

    pub fn binds_arguments(&self) -> bool {
        self.binds_arguments
    }

    pub fn method_receiver(&self) -> Option<usize> {
        self.method_receiver
    }

    pub fn enclosed_arguments(&self) -> &EnclosedArguments {
        &self.enclosed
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
