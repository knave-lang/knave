use super::display::{TextSpelling, TypeDisplay};
use super::pasted_type::PastedType;
use crate::types::ty::{Scheme, Type};

pub struct TypePaster;

impl TypePaster {
    pub fn paste(display: &TypeDisplay<'_>, pasted: &Type) -> PastedType {
        PastedType::new(Self::representation(display).show(pasted))
    }

    pub fn paste_as_code(display: &TypeDisplay<'_>, pasted: &Type) -> PastedType {
        Self::paste(&display.outside_messages(), pasted)
    }

    pub(in crate::types) fn paste_scheme_as_code(
        display: &TypeDisplay<'_>,
        pasted: &Scheme,
    ) -> PastedType {
        PastedType::new(Self::representation(&display.outside_messages()).scheme(pasted))
    }

    fn representation<'a>(display: &TypeDisplay<'a>) -> TypeDisplay<'a> {
        display.with_text(TextSpelling::Representation)
    }
}
