use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::ty::Scheme;
use crate::core::RustTemplate;

struct LoweredTemplate {
    template: Rc<RustTemplate>,
    scheme: Scheme,
}

#[derive(Default)]
pub struct LoweredTemplates {
    by_address: FxHashMap<*const RustTemplate, LoweredTemplate>,
}

impl LoweredTemplates {
    pub fn record(&mut self, template: &Rc<RustTemplate>, scheme: &Scheme) {
        let lowered = LoweredTemplate {
            template: Rc::clone(template),
            scheme: scheme.clone(),
        };
        self.by_address
            .insert(Rc::as_ptr(&lowered.template), lowered);
    }

    pub fn scheme(&self, template: &Rc<RustTemplate>) -> Option<&Scheme> {
        let lowered = self.by_address.get(&Rc::as_ptr(template))?;
        Some(&lowered.scheme)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::LoweredTemplates;
    use crate::core::{RustTemplate, TypeExpr, TypeExprKind};
    use crate::source::{SourceId, Span};
    use crate::types::ty::{Scheme, Type};

    struct LoweredFixture;

    impl LoweredFixture {
        fn template() -> Rc<RustTemplate> {
            Rc::new(RustTemplate {
                template: Rc::from("{0}"),
                type_expr: TypeExpr::new(TypeExprKind::Hole, Span::new(SourceId::new(0), 0..0)),
                clauses: Vec::new(),
            })
        }
    }

    #[test]
    fn two_templates_of_one_text_keep_their_own_schemes() {
        let (first, second) = (LoweredFixture::template(), LoweredFixture::template());
        let mut lowered = LoweredTemplates::default();
        lowered.record(&first, &Scheme::monomorphic(Type::unit()));
        lowered.record(&second, &Scheme::monomorphic(Type::bool()));
        let bodies = [&first, &second].map(|template| lowered.scheme(template).map(|it| &it.body));
        assert_eq!(bodies, [Some(&Type::unit()), Some(&Type::bool())]);
    }

    #[test]
    fn a_template_that_no_check_lowered_has_no_scheme() {
        let lowered = LoweredTemplates::default();
        assert!(lowered.scheme(&LoweredFixture::template()).is_none());
    }
}
