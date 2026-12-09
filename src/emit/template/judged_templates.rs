use std::cell::OnceCell;
use std::rc::Rc;

use super::Template;
use crate::core::ParsedTemplate;
use crate::emit::format_arguments::FormatArguments;
use crate::emit::memo::Memo;

#[derive(Default)]
pub struct JudgedTemplates {
    judged: Memo<Rc<str>, Rc<JudgedTemplate>>,
}

impl JudgedTemplates {
    pub fn template(&self, text: &Rc<str>) -> Template {
        let judged = self
            .judged
            .get_or_insert_with(text, || Rc::new(JudgedTemplate::of(text)));
        Template {
            parsed: judged.parsed.clone(),
            formatted: OnceCell::from(Rc::clone(&judged.formatted)),
        }
    }
}

struct JudgedTemplate {
    parsed: ParsedTemplate,
    formatted: Rc<[usize]>,
}

impl JudgedTemplate {
    fn of(text: &str) -> Self {
        let parsed = ParsedTemplate::parse(text).expect("the expansion stage checked the template");
        let formatted = FormatArguments::new(parsed.pieces()).formatted().into();
        Self { parsed, formatted }
    }
}
