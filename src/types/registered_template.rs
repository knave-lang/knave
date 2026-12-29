use std::cell::OnceCell;
use std::rc::Rc;

use super::synthetic_template::SyntheticTemplate;
use super::template_author::TemplateAuthor;
use super::template_ties::TemplateTies;
use crate::core::{NeverReturning, OperandUse, OperandUses, ParsedTemplate};

pub struct RegisteredTemplate {
    text: Rc<str>,
    author: TemplateAuthor,
    ties: Option<TemplateTies>,
    parsed: OnceCell<Option<Box<ParsedTemplate>>>,
    operand_uses: OnceCell<Box<OperandUses>>,
    never_returns: OnceCell<bool>,
}

impl RegisteredTemplate {
    pub fn declared(text: &Rc<str>, ties: Option<TemplateTies>) -> Self {
        Self {
            text: Rc::clone(text),
            author: TemplateAuthor::User,
            ties,
            parsed: OnceCell::new(),
            operand_uses: OnceCell::new(),
            never_returns: OnceCell::new(),
        }
    }

    pub fn written_by(self, author: TemplateAuthor) -> Self {
        Self { author, ..self }
    }

    pub fn synthetic(text: &Rc<str>) -> Self {
        let ties = SyntheticTemplate::named(text).map(SyntheticTemplate::ties);
        Self::declared(text, ties).written_by(Self::synthetic_author(text))
    }

    fn synthetic_author(text: &str) -> TemplateAuthor {
        if SyntheticTemplate::MAP_UPDATE.is_written_as(text) {
            TemplateAuthor::Prelude
        } else {
            TemplateAuthor::User
        }
    }

    pub fn widen(&mut self, ties: Option<TemplateTies>) {
        self.ties = TemplateTies::widened(self.ties.take(), ties);
    }

    pub fn read<T>(
        &self,
        absent: T,
        read: impl FnOnce(&ParsedTemplate, Option<&TemplateTies>) -> T,
    ) -> T {
        match self.parsed() {
            Some(parsed) => read(parsed, self.ties.as_ref()),
            None => absent,
        }
    }

    pub fn never_returns(&self) -> bool {
        *self.never_returns.get_or_init(|| {
            NeverReturning::may_be_written_in(&self.text)
                && self.parsed().is_some_and(NeverReturning::is_written_in)
        })
    }

    pub fn operand_use(&self, position: usize) -> OperandUse {
        match self.parsed() {
            Some(parsed) if parsed.borrows(position) => OperandUse::Borrowed,
            Some(parsed) if self.author == TemplateAuthor::User => {
                self.written_use(parsed, position)
            }
            _ => OperandUse::Taken,
        }
    }

    fn written_use(&self, parsed: &ParsedTemplate, position: usize) -> OperandUse {
        self.operand_uses
            .get_or_init(|| Box::new(OperandUses::of(parsed)))
            .at(position)
    }

    #[cfg(test)]
    pub fn ties(&self) -> Option<&TemplateTies> {
        self.ties.as_ref()
    }

    fn parsed(&self) -> Option<&ParsedTemplate> {
        self.parsed
            .get_or_init(|| ParsedTemplate::parse(&self.text).ok().map(Box::new))
            .as_deref()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::RegisteredTemplate;
    use crate::core::OperandUse;
    use crate::types::SyntheticTemplate;
    use crate::types::template_author::TemplateAuthor;
    use crate::types::template_ties::TemplateTies;

    struct RegisteredFixture;

    impl RegisteredFixture {
        fn ties_read(template: &RegisteredTemplate) -> Option<Option<TemplateTies>> {
            template.read(None, |_, ties| Some(ties.cloned()))
        }
    }

    #[test]
    fn a_compiler_template_takes_the_ties_of_its_synthetic_record_or_none() {
        let look_up = RegisteredTemplate::synthetic(&Rc::from(SyntheticTemplate::LOOK_UP.text()));
        let unknown = RegisteredTemplate::synthetic(&Rc::from("&{0}[0]"));
        assert_eq!(
            RegisteredFixture::ties_read(&look_up),
            Some(Some(SyntheticTemplate::LOOK_UP.ties()))
        );
        assert_eq!(RegisteredFixture::ties_read(&unknown), Some(None));
    }

    #[test]
    fn a_template_that_does_not_parse_reads_as_absent() {
        let broken = RegisteredTemplate::declared(&Rc::from("{0"), Some(TemplateTies::default()));
        assert_eq!(RegisteredFixture::ties_read(&broken), None);
    }

    #[test]
    fn only_a_user_template_may_leave_an_operand_it_does_not_mark() {
        let template = || RegisteredTemplate::declared(&Rc::from("{0}.len() + {&1}.len()"), None);
        let uses = |template: RegisteredTemplate| [0, 1].map(|at| template.operand_use(at));
        assert_eq!(
            uses(template()),
            [OperandUse::PossiblyTaken, OperandUse::Borrowed]
        );
        assert_eq!(
            uses(template().written_by(TemplateAuthor::Prelude)),
            [OperandUse::Taken, OperandUse::Borrowed]
        );
    }

    #[test]
    fn a_map_update_takes_the_operands_that_its_text_does_not_show() {
        let update = RegisteredTemplate::synthetic(&Rc::from(SyntheticTemplate::MAP_UPDATE.text()));
        assert_eq!(
            [0, 1, 2, 3].map(|at| update.operand_use(at)),
            [OperandUse::Taken; 4]
        );
    }

    #[test]
    fn widening_a_template_keeps_the_ties_of_both_types() {
        let mut template =
            RegisteredTemplate::declared(&Rc::from("{0}"), Some(TemplateTies::new(&[0], &[])));
        template.widen(Some(TemplateTies::new(&[], &[0])));
        assert_eq!(template.ties(), Some(&TemplateTies::new(&[0], &[0])));
    }
}
