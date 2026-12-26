use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::shared_schemes::SharedSchemes;
use crate::core::RustTemplate;
use crate::types::ty::Scheme;

enum WrittenScheme {
    CarriesClosures(Rc<Scheme>),
    CarriesNone(Rc<Scheme>),
}

impl WrittenScheme {
    fn new(scheme: Rc<Scheme>, carried: Option<&Scheme>) -> Self {
        match carried {
            Some(_) => Self::CarriesClosures(scheme),
            None => Self::CarriesNone(scheme),
        }
    }

    fn is_same(&self, other: &Self) -> bool {
        Rc::ptr_eq(self.scheme(), other.scheme())
            && self.carried().is_some() == other.carried().is_some()
    }

    fn scheme(&self) -> &Rc<Scheme> {
        let (Self::CarriesClosures(scheme) | Self::CarriesNone(scheme)) = self;
        scheme
    }

    fn carried(&self) -> Option<&Scheme> {
        match self {
            Self::CarriesClosures(scheme) => Some(scheme),
            Self::CarriesNone(_) => None,
        }
    }
}

struct TextSchemes {
    first: WrittenScheme,
    others: Vec<(Rc<RustTemplate>, WrittenScheme)>,
}

impl TextSchemes {
    fn starting_with(first: WrittenScheme) -> Self {
        Self {
            first,
            others: Vec::new(),
        }
    }

    fn of(&self, template: &Rc<RustTemplate>) -> &WrittenScheme {
        (self.others.iter())
            .find(|(other, _)| Rc::ptr_eq(other, template))
            .map_or(&self.first, |(_, scheme)| scheme)
    }
}

#[derive(Default)]
pub struct WrittenSchemes {
    by_text: FxHashMap<Rc<str>, TextSchemes>,
    shared: SharedSchemes,
}

impl WrittenSchemes {
    pub fn record(
        &mut self,
        template: &Rc<RustTemplate>,
        scheme: &Scheme,
        carried: Option<&Scheme>,
    ) {
        let written = WrittenScheme::new(self.shared.share(scheme), carried);
        match self.by_text.get_mut(&template.template) {
            Some(known) if known.first.is_same(&written) => {}
            Some(known) => known.others.push((Rc::clone(template), written)),
            None => {
                let schemes = TextSchemes::starting_with(written);
                self.by_text.insert(Rc::clone(&template.template), schemes);
            }
        }
    }

    pub fn scheme(&self, template: &Rc<RustTemplate>) -> Option<&Scheme> {
        Some(self.of(template)?.scheme())
    }

    pub fn carried(&self, template: &Rc<RustTemplate>) -> Option<&Scheme> {
        self.of(template)?.carried()
    }

    fn of(&self, template: &Rc<RustTemplate>) -> Option<&WrittenScheme> {
        let schemes = self.by_text.get(&template.template)?;
        Some(schemes.of(template))
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::WrittenSchemes;
    use crate::core::{RustTemplate, TextOrigin, TypeExpr, TypeExprKind};
    use crate::source::{SourceId, Span};
    use crate::types::ty::{Scheme, Type};

    struct WrittenFixture {
        schemes: WrittenSchemes,
        templates: Vec<Rc<RustTemplate>>,
    }

    impl WrittenFixture {
        fn template() -> Rc<RustTemplate> {
            Rc::new(RustTemplate {
                template: Rc::from("{0}"),
                type_expr: TypeExpr::new(TypeExprKind::Hole, Span::new(SourceId::new(0), 0..0)),
                clauses: Vec::new(),
                native: None,
                origin: TextOrigin::Written,
            })
        }

        fn recording(bodies: &[Type]) -> Self {
            let mut schemes = WrittenSchemes::default();
            let record = |body: &Type| {
                let template = Self::template();
                let scheme = Scheme::monomorphic(body.clone());
                let carried = (*body == Type::unit()).then_some(&scheme);
                schemes.record(&template, &scheme, carried);
                template
            };
            let templates = bodies.iter().map(record).collect();
            Self { schemes, templates }
        }

        fn bodies<'s>(
            &'s self,
            scheme_of: impl Fn(&'s WrittenSchemes, &Rc<RustTemplate>) -> Option<&'s Scheme>,
        ) -> Vec<Option<Type>> {
            (self.templates.iter())
                .map(|template| {
                    scheme_of(&self.schemes, template).map(|scheme| scheme.body.clone())
                })
                .collect()
        }
    }

    #[test]
    fn templates_of_one_text_keep_their_own_schemes() {
        for bodies in [
            [Type::unit(), Type::bool()],
            [Type::bool(), Type::unit()],
            [Type::unit(), Type::unit()],
            [Type::bool(), Type::shared(Type::bool())],
        ] {
            let fixture = WrittenFixture::recording(&bodies);
            let kept = fixture.bodies(WrittenSchemes::scheme);
            assert_eq!(kept, bodies.map(Some));
        }
    }

    #[test]
    fn only_a_scheme_that_carries_a_closure_is_carried() {
        let fixture = WrittenFixture::recording(&[Type::unit(), Type::bool()]);
        assert_eq!(
            fixture.bodies(WrittenSchemes::carried),
            [Some(Type::unit()), None]
        );
    }

    #[test]
    fn two_templates_of_one_shape_may_differ_in_the_closure_that_they_carry() {
        let mut schemes = WrittenSchemes::default();
        let scheme = Scheme::monomorphic(Type::unit());
        let (carrying, plain) = (WrittenFixture::template(), WrittenFixture::template());
        schemes.record(&carrying, &scheme, Some(&scheme));
        schemes.record(&plain, &scheme, None);
        assert!(schemes.carried(&carrying).is_some());
        assert!(schemes.carried(&plain).is_none());
    }

    #[test]
    fn a_template_that_no_check_recorded_has_no_scheme() {
        let schemes = WrittenSchemes::default();
        assert!(schemes.scheme(&WrittenFixture::template()).is_none());
    }
}
