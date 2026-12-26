use std::borrow::Cow;
use std::rc::Rc;

use crate::core::RustTemplate;
use crate::types::{GenericId, SyntheticTemplate, TemplateBorrows, Type};

pub struct InlineSignature;

impl InlineSignature {
    pub fn of<'t>(
        templates: &'t TemplateBorrows,
        template: &Rc<RustTemplate>,
        instantiated: &Type,
    ) -> Option<Cow<'t, Type>> {
        match templates.inline().carried_scheme(template) {
            Some(scheme) => Some(Cow::Borrowed(&scheme.body)),
            None => Self::storing(template, instantiated).map(Cow::Owned),
        }
    }

    fn storing(template: &RustTemplate, instantiated: &Type) -> Option<Type> {
        if !SyntheticTemplate::stores_item(template) {
            return None;
        }
        let item = instantiated.parameters()?.last()?;
        Some(instantiated.map_parts(|part| Self::generic_over(item, part)))
    }

    fn generic_over(item: &Type, ty: &Type) -> Type {
        if ty == item {
            Type::Generic(GenericId::new(0))
        } else {
            ty.map_parts(|part| Self::generic_over(item, part))
        }
    }
}
