use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::lent_text::LentText;
use crate::core::RustTemplate;
use crate::source::Span;
use crate::types::ty::{GenericParam, Scheme, Type};

pub struct TextViewRow {
    pub(in crate::types) lent: Type,
    pub(in crate::types) view: Type,
    pub(in crate::types) template: Rc<RustTemplate>,
    pub(in crate::types) scheme: Type,
    pub(in crate::types) params: Vec<GenericParam>,
    pub(in crate::types) span: Span,
    pub(in crate::types) lent_span: Span,
}

impl TextViewRow {
    pub(in crate::types) fn new(
        scheme: Scheme,
        template: Rc<RustTemplate>,
        (span, lent_span): (Span, Span),
    ) -> Self {
        let Type::Function(_, parameters, view) = &scheme.body else {
            unreachable!("a text view's template holds its `(fn (lent) view)` scheme")
        };
        Self {
            lent: parameters[0].clone(),
            view: (**view).clone(),
            template,
            scheme: scheme.body,
            params: scheme.params,
            span,
            lent_span,
        }
    }

    pub fn template(&self) -> &Rc<RustTemplate> {
        &self.template
    }

    pub fn scheme(&self) -> &Type {
        &self.scheme
    }

    pub fn view(&self) -> &Type {
        &self.view
    }

    pub fn lends_owned_text(&self) -> bool {
        LentText::new(&self.lent).is_owned()
    }

    pub fn generic_scheme(&self) -> Scheme {
        Scheme {
            lifetimes: Vec::new(),
            params: self.params.clone(),
            body: self.scheme.clone(),
        }
    }

    pub(super) fn over(&self, text: &Type) -> Self {
        let named = (self.params.iter())
            .map(|param| (param.id, text.clone()))
            .collect::<FxHashMap<_, _>>();
        Self {
            lent: self.lent.substitute(&named),
            view: self.view.clone(),
            template: Rc::clone(&self.template),
            scheme: self.scheme.substitute(&named),
            params: Vec::new(),
            span: self.span,
            lent_span: self.lent_span,
        }
    }
}
