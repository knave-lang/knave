use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::inline_scheme::InlineScheme;
use super::written_schemes::WrittenSchemes;
use crate::core::RustTemplate;
use crate::types::registered_template::RegisteredTemplate;
use crate::types::synthetic_template::SyntheticTemplate;
use crate::types::template_ties::TemplateTies;
use crate::types::ty::Scheme;

#[derive(Default)]
pub struct InlineTemplates {
    written: FxHashMap<Rc<str>, RegisteredTemplate>,
    schemes: Option<FxHashMap<Rc<str>, InlineScheme>>,
    by_template: WrittenSchemes,
    compiler: RefCell<FxHashMap<Rc<str>, RegisteredTemplate>>,
}

impl InlineTemplates {
    pub fn keeping_schemes() -> Self {
        Self {
            schemes: Some(FxHashMap::default()),
            ..Self::default()
        }
    }

    pub fn register(
        &mut self,
        template: &Rc<RustTemplate>,
        scheme: &Scheme,
        ties: Option<TemplateTies>,
    ) {
        self.widen_scheme(&template.template, scheme);
        self.widen_ties(&template.template, ties);
    }

    pub fn record_written(
        &mut self,
        template: &Rc<RustTemplate>,
        scheme: &Scheme,
        carried: Option<&Scheme>,
    ) {
        self.by_template.record(template, scheme, carried);
    }

    fn widen_scheme(&mut self, text: &Rc<str>, scheme: &Scheme) {
        if let Some(schemes) = &mut self.schemes {
            let widened = match schemes.remove(text) {
                Some(known) => known.widened(scheme),
                None => InlineScheme::One(Rc::new(scheme.clone())),
            };
            schemes.insert(Rc::clone(text), widened);
        }
    }

    fn widen_ties(&mut self, text: &Rc<str>, ties: Option<TemplateTies>) {
        match self.written.get_mut(text) {
            Some(known) => known.widen(ties),
            None => {
                let template = RegisteredTemplate::declared(text, ties);
                self.written.insert(Rc::clone(text), template);
            }
        }
    }

    pub fn carried_scheme(&self, template: &Rc<RustTemplate>) -> Option<&Scheme> {
        self.by_template.carried(template)
    }

    pub fn written_scheme(&self, template: &Rc<RustTemplate>) -> Option<&Scheme> {
        (template.has_written_type())
            .then(|| self.by_template.scheme(template))
            .flatten()
    }

    pub fn scheme(&self, text: &str) -> Option<&Scheme> {
        self.schemes
            .as_ref()?
            .get(text)
            .and_then(InlineScheme::single)
    }

    pub fn read<T>(
        &self,
        template: &RustTemplate,
        read: impl FnOnce(&RegisteredTemplate) -> T,
    ) -> T {
        match self.written.get(&template.template) {
            Some(written) if !Self::is_compiler(template) => read(written),
            _ => self.read_compiler(&template.template, read),
        }
    }

    #[cfg(test)]
    pub fn written(&self) -> impl Iterator<Item = (&Rc<str>, &RegisteredTemplate)> {
        self.written.iter()
    }

    fn read_compiler<T>(&self, text: &Rc<str>, read: impl FnOnce(&RegisteredTemplate) -> T) -> T {
        let mut compiler = self.compiler.borrow_mut();
        let template = compiler
            .entry(Rc::clone(text))
            .or_insert_with(|| RegisteredTemplate::synthetic(text));
        read(template)
    }

    fn is_compiler(template: &RustTemplate) -> bool {
        !template.has_written_type() && SyntheticTemplate::named(&template.template).is_some()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::InlineTemplates;
    use crate::core::{PrimitiveType, RustTemplate, TextOrigin, TypeExpr, TypeExprKind};
    use crate::source::{SourceId, Span};
    use crate::types::SyntheticTemplate;
    use crate::types::template_ties::TemplateTies;
    use crate::types::ty::{Scheme, Type};

    struct InlineFixture;

    impl InlineFixture {
        fn template(text: &str, kind: TypeExprKind) -> Rc<RustTemplate> {
            Rc::new(RustTemplate {
                template: Rc::from(text),
                type_expr: TypeExpr::new(kind, Span::new(SourceId::new(0), 0..0)),
                clauses: Vec::new(),
                native: None,
                origin: TextOrigin::Written,
            })
        }

        fn written(text: &str) -> Rc<RustTemplate> {
            Self::template(text, TypeExprKind::Primitive(PrimitiveType::I64))
        }

        fn scheme() -> Scheme {
            Scheme {
                lifetimes: Vec::new(),
                params: Vec::new(),
                body: Type::unit(),
            }
        }

        fn ties(templates: &InlineTemplates, template: &RustTemplate) -> Option<TemplateTies> {
            templates.read(template, |registered| {
                registered.read(None, |_, ties| ties.cloned())
            })
        }
    }

    #[test]
    fn a_template_read_before_its_second_type_keeps_the_ties_of_both() {
        let mut templates = InlineTemplates::default();
        let written = InlineFixture::written("{0}");
        templates.register(
            &written,
            &InlineFixture::scheme(),
            Some(TemplateTies::new(&[], &[0])),
        );
        assert_eq!(
            InlineFixture::ties(&templates, &written),
            Some(TemplateTies::new(&[], &[0]))
        );
        templates.register(
            &written,
            &InlineFixture::scheme(),
            Some(TemplateTies::new(&[0], &[])),
        );
        assert_eq!(
            InlineFixture::ties(&templates, &written),
            Some(TemplateTies::new(&[0], &[0]))
        );
    }

    #[test]
    fn a_text_registered_twice_with_one_shape_keeps_its_scheme() {
        let mut templates = InlineTemplates::keeping_schemes();
        let written = InlineFixture::written("{0}");
        templates.register(&written, &InlineFixture::scheme(), None);
        templates.register(&written, &InlineFixture::scheme(), None);
        assert_eq!(
            templates.scheme("{0}").map(|scheme| &scheme.body),
            Some(&Type::unit())
        );
    }

    #[test]
    fn a_text_registered_with_two_shapes_has_no_single_scheme() {
        let mut templates = InlineTemplates::keeping_schemes();
        let written = InlineFixture::written("{0}");
        let mut other = InlineFixture::scheme();
        other.body = Type::bool();
        templates.register(&written, &InlineFixture::scheme(), None);
        templates.register(&written, &other, None);
        assert!(templates.scheme("{0}").is_none());
    }

    #[test]
    fn a_compiler_template_has_no_written_scheme_beside_a_written_one_of_the_same_text() {
        let text = SyntheticTemplate::LOOK_UP.text();
        let mut templates = InlineTemplates::default();
        let written = InlineFixture::written(text);
        templates.record_written(&written, &InlineFixture::scheme(), None);
        assert!(templates.written_scheme(&written).is_some());
        let compiler = InlineFixture::template(text, TypeExprKind::Hole);
        assert!(templates.written_scheme(&compiler).is_none());
    }

    #[test]
    fn a_check_that_drops_schemes_keeps_none() {
        let mut templates = InlineTemplates::default();
        let written = InlineFixture::written("{0}");
        templates.register(&written, &InlineFixture::scheme(), None);
        assert!(templates.scheme("{0}").is_none());
    }

    #[test]
    fn a_compiler_call_keeps_its_record_beside_a_written_template_of_the_same_text() {
        let text = SyntheticTemplate::LOOK_UP.text();
        let mut templates = InlineTemplates::default();
        let written = InlineFixture::written(text);
        templates.register(&written, &InlineFixture::scheme(), None);
        let compiler = InlineFixture::template(text, TypeExprKind::Hole);
        assert_eq!(InlineFixture::ties(&templates, &written), None);
        assert_eq!(
            InlineFixture::ties(&templates, &compiler),
            Some(SyntheticTemplate::LOOK_UP.ties())
        );
    }
}
