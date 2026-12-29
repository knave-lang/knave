use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::inline_scheme::InlineScheme;
use crate::core::RustTemplate;
use crate::types::ty::Scheme;

struct CarriedScheme {
    template: Rc<RustTemplate>,
    scheme: Option<Scheme>,
}

struct TextSchemes {
    first: Option<Box<Scheme>>,
    others: Vec<CarriedScheme>,
}

impl TextSchemes {
    fn starting_with(carried: Option<&Scheme>) -> Self {
        Self {
            first: carried.cloned().map(Box::new),
            others: Vec::new(),
        }
    }

    fn add(&mut self, template: &Rc<RustTemplate>, carried: Option<&Scheme>) {
        if !self.starts_with(carried) {
            self.others.push(CarriedScheme {
                template: Rc::clone(template),
                scheme: carried.cloned(),
            });
        }
    }

    fn starts_with(&self, carried: Option<&Scheme>) -> bool {
        match (&self.first, carried) {
            (Some(first), Some(carried)) => InlineScheme::same_shape(first, carried),
            (first, carried) => first.is_none() && carried.is_none(),
        }
    }

    fn scheme(&self, template: &Rc<RustTemplate>) -> Option<&Scheme> {
        (self.others.iter())
            .find(|other| Rc::ptr_eq(&other.template, template))
            .map_or(self.first.as_deref(), |other| other.scheme.as_ref())
    }
}

#[derive(Default)]
pub struct CarriedSchemes {
    by_text: FxHashMap<Rc<str>, TextSchemes>,
}

impl CarriedSchemes {
    pub fn record(&mut self, template: &Rc<RustTemplate>, carried: Option<&Scheme>) {
        match self.by_text.get_mut(&template.template) {
            Some(schemes) => schemes.add(template, carried),
            None => {
                let schemes = TextSchemes::starting_with(carried);
                self.by_text.insert(Rc::clone(&template.template), schemes);
            }
        }
    }

    pub fn scheme(&self, template: &Rc<RustTemplate>) -> Option<&Scheme> {
        self.by_text.get(&template.template)?.scheme(template)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::CarriedSchemes;
    use crate::core::{RustTemplate, TextOrigin, TypeExpr, TypeExprKind};
    use crate::source::{SourceId, Span};
    use crate::types::ty::{Scheme, Type};

    struct CarriedFixture;

    impl CarriedFixture {
        fn template() -> Rc<RustTemplate> {
            Rc::new(RustTemplate {
                template: Rc::from("{0}"),
                type_expr: TypeExpr::new(TypeExprKind::Hole, Span::new(SourceId::new(0), 0..0)),
                clauses: Vec::new(),
                lent: None,
                native: None,
                origin: TextOrigin::Written,
            })
        }

        fn after_recording<const COUNT: usize>(
            bodies: [Option<Type>; COUNT],
        ) -> [Option<Type>; COUNT] {
            let mut schemes = CarriedSchemes::default();
            let templates = bodies.map(|body| {
                let template = Self::template();
                schemes.record(&template, body.map(Scheme::monomorphic).as_ref());
                template
            });
            templates.map(|template| schemes.scheme(&template).map(|scheme| scheme.body.clone()))
        }
    }

    #[test]
    fn templates_of_one_text_keep_their_own_schemes() {
        for bodies in [
            [Some(Type::unit()), Some(Type::bool())],
            [Some(Type::unit()), None],
            [None, Some(Type::unit())],
            [Some(Type::unit()), Some(Type::unit())],
        ] {
            assert_eq!(CarriedFixture::after_recording(bodies.clone()), bodies);
        }
    }

    #[test]
    fn a_template_that_no_check_recorded_has_no_scheme() {
        let schemes = CarriedSchemes::default();
        assert!(schemes.scheme(&CarriedFixture::template()).is_none());
    }
}
