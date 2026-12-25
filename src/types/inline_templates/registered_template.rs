use std::cell::OnceCell;
use std::rc::Rc;

use super::super::synthetic_template::SyntheticTemplate;
use super::super::template_ties::TemplateTies;
use super::super::ty::Scheme;
use super::inline_scheme::InlineScheme;
use crate::core::ParsedTemplate;

pub struct RegisteredTemplate {
    text: Rc<str>,
    ties: Option<TemplateTies>,
    tied_scheme: Option<InlineScheme>,
    parsed: OnceCell<Option<Box<ParsedTemplate>>>,
}

impl RegisteredTemplate {
    pub fn declared(text: &Rc<str>, ties: Option<TemplateTies>) -> Self {
        Self {
            text: Rc::clone(text),
            ties,
            tied_scheme: None,
            parsed: OnceCell::new(),
        }
    }

    pub fn inline(text: &Rc<str>, scheme: &Scheme, ties: Option<TemplateTies>) -> Self {
        let is_tied = Self::ties_a_position(ties.as_ref());
        Self {
            tied_scheme: is_tied.then(|| InlineScheme::One(Rc::new(scheme.clone()))),
            ..Self::declared(text, ties)
        }
    }

    pub fn synthetic(text: &Rc<str>) -> Self {
        Self::declared(
            text,
            SyntheticTemplate::named(text).map(SyntheticTemplate::ties),
        )
    }

    pub fn widen(&mut self, scheme: &Scheme, ties: Option<TemplateTies>) {
        let known = self.tied_scheme.take();
        self.tied_scheme = known.map(|known| known.widened(scheme));
        let known = self.ties.take();
        self.ties = known.zip(ties).map(|(known, ties)| known | ties);
    }

    fn ties_a_position(ties: Option<&TemplateTies>) -> bool {
        ties.is_some_and(|ties| *ties != TemplateTies::default())
    }

    pub fn tied_scheme(&self) -> Option<&Scheme> {
        self.tied_scheme.as_ref()?.single()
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
    use crate::types::SyntheticTemplate;
    use crate::types::template_ties::TemplateTies;
    use crate::types::ty::{Scheme, Type};

    struct RegisteredFixture;

    impl RegisteredFixture {
        fn scheme(body: Type) -> Scheme {
            Scheme {
                lifetimes: Vec::new(),
                params: Vec::new(),
                body,
            }
        }

        fn inline(body: Type, ties: TemplateTies) -> RegisteredTemplate {
            RegisteredTemplate::inline(&Rc::from("{0}"), &Self::scheme(body), Some(ties))
        }

        fn tied() -> TemplateTies {
            TemplateTies::new(&[], &[0])
        }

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
    fn widening_a_template_keeps_the_ties_of_both_types() {
        let mut template =
            RegisteredTemplate::declared(&Rc::from("{0}"), Some(TemplateTies::new(&[0], &[])));
        template.widen(
            &RegisteredFixture::scheme(Type::unit()),
            Some(TemplateTies::new(&[], &[0])),
        );
        assert_eq!(template.ties(), Some(&TemplateTies::new(&[0], &[0])));
    }

    #[test]
    fn a_template_unsettled_at_one_type_is_unsettled() {
        let mut template =
            RegisteredTemplate::synthetic(&Rc::from(SyntheticTemplate::LOOK_UP.text()));
        template.widen(&RegisteredFixture::scheme(Type::unit()), None);
        assert_eq!(RegisteredFixture::ties_read(&template), Some(None));
    }

    #[test]
    fn a_template_keeps_its_scheme_only_when_it_ties_a_parameter() {
        let tied = RegisteredFixture::inline(Type::bool(), RegisteredFixture::tied());
        let untied = RegisteredFixture::inline(Type::bool(), TemplateTies::default());
        assert_eq!(
            tied.tied_scheme().map(|scheme| &scheme.body),
            Some(&Type::bool())
        );
        assert!(untied.tied_scheme().is_none());
    }

    #[test]
    fn a_template_widened_by_another_type_keeps_no_scheme() {
        let tied = RegisteredFixture::tied;
        for (first, second) in [(tied(), tied()), (TemplateTies::default(), tied())] {
            let mut template = RegisteredFixture::inline(Type::bool(), first);
            template.widen(&RegisteredFixture::scheme(Type::unit()), Some(second));
            assert!(template.tied_scheme().is_none());
        }
    }

    #[test]
    fn a_template_widened_by_its_own_type_keeps_its_scheme() {
        let mut template = RegisteredFixture::inline(Type::bool(), RegisteredFixture::tied());
        template.widen(
            &RegisteredFixture::scheme(Type::bool()),
            Some(RegisteredFixture::tied()),
        );
        assert!(template.tied_scheme().is_some());
    }
}
