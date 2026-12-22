use super::display::{TypeDisplay, TypeSpelling};
use super::pasted_type::PastedType;
use super::ty::{Scheme, Type};

pub struct TypePaster;

impl TypePaster {
    pub fn paste(display: &TypeDisplay<'_>, pasted: &Type) -> PastedType {
        PastedType::new(Self::representation(display).show(pasted))
    }

    pub fn paste_scheme(display: &TypeDisplay<'_>, pasted: &Scheme) -> PastedType {
        PastedType::new(Self::representation(display).scheme(pasted))
    }

    fn representation<'a>(display: &TypeDisplay<'a>) -> TypeDisplay<'a> {
        display.with_spelling(TypeSpelling::Representation)
    }
}
