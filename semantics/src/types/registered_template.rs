use std::cell::OnceCell;
use std::rc::Rc;

use super::inline_templates::InlineScheme;
use super::synthetic_template::SyntheticTemplate;
use super::template_ties::TemplateTies;
use super::ty::Scheme;
use crate::core::ParsedTemplate;

pub struct RegisteredTemplate {
    text: Rc<str>,
    ties: Option<TemplateTies>,
    signatures: Vec<Scheme>,
    parsed: OnceCell<Option<Box<ParsedTemplate>>>,
}

impl RegisteredTemplate {
    pub fn declared(text: &Rc<str>, ties: Option<TemplateTies>) -> Self {
        Self {
            text: Rc::clone(text),
            ties,
            signatures: Vec::new(),
            parsed: OnceCell::new(),
        }
    }

    pub fn synthetic(text: &Rc<str>) -> Self {
        Self::declared(
            text,
            SyntheticTemplate::named(text).map(SyntheticTemplate::ties),
        )
    }

    pub fn inline(text: &Rc<str>, scheme: &Scheme, ties: Option<TemplateTies>) -> Self {
        let mut template = Self::declared(text, ties);
        template.keep_signature(scheme);
        template
    }

    pub fn widen(&mut self, scheme: &Scheme, ties: Option<TemplateTies>) {
        self.ties = (self.ties.take().zip(ties)).map(|(known, other)| known | other);
        self.keep_signature(scheme);
    }

    pub fn signatures(&self) -> &[Scheme] {
        &self.signatures
    }

    fn keep_signature(&mut self, scheme: &Scheme) {
        let is_known = self
            .signatures
            .iter()
            .any(|known| InlineScheme::same_shape(known, scheme));
        if !is_known && Self::ties_an_argument(self.ties.as_ref()) {
            self.signatures.reserve_exact(1);
            self.signatures.push(scheme.clone());
        }
    }

    fn ties_an_argument(ties: Option<&TemplateTies>) -> bool {
        ties.is_some_and(|ties| *ties != TemplateTies::default())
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
    use crate::types::template_ties::TemplateTies;
    use crate::types::{ClosureKind, GenericId, GenericParam, Scheme, SyntheticTemplate, Type};

    struct RegisteredFixture;

    impl RegisteredFixture {
        fn returning_its(argument: usize) -> Scheme {
            let ids = [0, 1].map(GenericId::new);
            let generics = ids.map(Type::Generic);
            let result = Box::new(generics[argument].clone());
            Scheme {
                lifetimes: Vec::new(),
                params: ids
                    .map(|id| GenericParam {
                        id,
                        name: Rc::from("part"),
                        bounds: Vec::new(),
                    })
                    .to_vec(),
                body: Type::Function(ClosureKind::Fn, generics.to_vec(), result),
            }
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
        let scheme = RegisteredFixture::returning_its(0);
        template.widen(&scheme, Some(TemplateTies::new(&[], &[0])));
        assert_eq!(template.ties(), Some(&TemplateTies::new(&[0], &[0])));
    }

    #[test]
    fn a_template_unsettled_at_one_type_is_unsettled() {
        let mut template =
            RegisteredTemplate::declared(&Rc::from("{0}"), Some(TemplateTies::new(&[0], &[])));
        template.widen(&RegisteredFixture::returning_its(0), None);
        assert_eq!(template.ties(), None);
    }

    #[test]
    fn a_template_keeps_each_type_it_is_written_with_once() {
        let ties = || Some(TemplateTies::new(&[], &[0]));
        let [first, second] = [0, 1].map(RegisteredFixture::returning_its);
        let mut template = RegisteredTemplate::inline(&Rc::from("{0}"), &first, ties());
        template.widen(&first, ties());
        template.widen(&second, ties());
        let kept: Vec<&Type> = template
            .signatures()
            .iter()
            .map(|kept| &kept.body)
            .collect();
        assert_eq!(kept, [&first.body, &second.body]);
    }

    #[test]
    fn a_template_that_ties_no_argument_keeps_no_type() {
        let scheme = RegisteredFixture::returning_its(0);
        let untied = Some(TemplateTies::default());
        let template = RegisteredTemplate::inline(&Rc::from("{0}"), &scheme, untied);
        assert!(template.signatures().is_empty());
    }
}
