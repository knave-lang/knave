use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::carried_schemes::CarriedSchemes;
use super::inline_shapes::InlineShapes;
use crate::core::RustTemplate;
use crate::types::registered_template::RegisteredTemplate;
use crate::types::synthetic_template::SyntheticTemplate;
use crate::types::template_ties::TemplateTies;
use crate::types::ty::{Scheme, Type};

#[derive(Default)]
pub struct InlineTemplates {
    written: FxHashMap<Rc<str>, RegisteredTemplate>,
    schemes: Option<FxHashMap<Rc<str>, InlineShapes>>,
    carried: CarriedSchemes,
    compiler: RefCell<FxHashMap<Rc<str>, RegisteredTemplate>>,
}

impl InlineTemplates {
    pub fn keeping_schemes() -> Self {
        Self {
            schemes: Some(FxHashMap::default()),
            ..Self::default()
        }
    }

    pub fn register(&mut self, template: &Rc<RustTemplate>, scheme: &Scheme, ties: TemplateTies) {
        self.widen_scheme(&template.template, scheme);
        self.widen_template(&template.template, scheme, ties);
    }

    pub fn record_carried(&mut self, template: &Rc<RustTemplate>, carried: Option<&Scheme>) {
        self.carried.record(template, carried);
    }

    fn widen_scheme(&mut self, text: &Rc<str>, scheme: &Scheme) {
        if let Some(schemes) = &mut self.schemes {
            schemes.entry(Rc::clone(text)).or_default().add(scheme);
        }
    }

    fn widen_template(&mut self, text: &Rc<str>, scheme: &Scheme, ties: TemplateTies) {
        match self.written.get_mut(text) {
            Some(known) => known.widen(scheme, ties),
            None => {
                let template = RegisteredTemplate::inline(text, scheme, ties);
                self.written.insert(Rc::clone(text), template);
            }
        }
    }

    pub fn carried_scheme(&self, template: &Rc<RustTemplate>) -> Option<&Scheme> {
        self.carried.scheme(template)
    }

    pub fn scheme(&self, text: &str, used: &Type) -> Option<&Scheme> {
        self.schemes.as_ref()?.get(text)?.instantiated_as(used)
    }

    pub fn signatures(&self, template: &RustTemplate) -> &[Scheme] {
        self.written
            .get(&template.template)
            .filter(|_| !Self::is_compiler(template))
            .map_or(&[], RegisteredTemplate::signatures)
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
        fn written(text: &str) -> Rc<RustTemplate> {
            Self::template(text, TypeExprKind::Primitive(PrimitiveType::I64))
        }

        fn template(text: &str, kind: TypeExprKind) -> Rc<RustTemplate> {
            Rc::new(RustTemplate {
                template: Rc::from(text),
                type_expr: TypeExpr::new(kind, Span::new(SourceId::new(0), 0..0)),
                clauses: Vec::new(),
                lent: None,
                native: None,
                origin: TextOrigin::Written,
            })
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
            TemplateTies::new(&[], &[0]),
        );
        assert_eq!(
            InlineFixture::ties(&templates, &written),
            Some(TemplateTies::new(&[], &[0]))
        );
        templates.register(
            &written,
            &InlineFixture::scheme(),
            TemplateTies::new(&[0], &[]),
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
        templates.register(&written, &InlineFixture::scheme(), TemplateTies::default());
        templates.register(&written, &InlineFixture::scheme(), TemplateTies::default());
        assert_eq!(
            templates
                .scheme("{0}", &Type::unit())
                .map(|scheme| &scheme.body),
            Some(&Type::unit())
        );
    }

    #[test]
    fn a_text_registered_with_two_shapes_keeps_the_scheme_of_each() {
        let mut templates = InlineTemplates::keeping_schemes();
        let written = InlineFixture::written("{0}");
        let mut other = InlineFixture::scheme();
        other.body = Type::bool();
        templates.register(&written, &InlineFixture::scheme(), TemplateTies::default());
        templates.register(&written, &other, TemplateTies::default());
        for shape in [Type::unit(), Type::bool()] {
            let kept = templates.scheme("{0}", &shape).map(|scheme| &scheme.body);
            assert_eq!(kept, Some(&shape));
        }
    }

    #[test]
    fn a_check_that_drops_schemes_keeps_none() {
        let mut templates = InlineTemplates::default();
        let written = InlineFixture::written("{0}");
        templates.register(&written, &InlineFixture::scheme(), TemplateTies::default());
        assert!(templates.scheme("{0}", &Type::unit()).is_none());
    }

    #[test]
    fn a_compiler_call_keeps_its_record_beside_a_written_template_of_the_same_text() {
        let text = SyntheticTemplate::LOOK_UP.text();
        let mut templates = InlineTemplates::default();
        let written = InlineFixture::written(text);
        templates.register(&written, &InlineFixture::scheme(), TemplateTies::default());
        let compiler = InlineFixture::template(text, TypeExprKind::Hole);
        assert_eq!(
            InlineFixture::ties(&templates, &written),
            Some(TemplateTies::default())
        );
        assert_eq!(
            InlineFixture::ties(&templates, &compiler),
            Some(SyntheticTemplate::LOOK_UP.ties())
        );
    }
}
