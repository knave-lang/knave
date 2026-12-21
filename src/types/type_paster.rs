use super::display::{TextSpelling, TypeDisplay};
use super::pasted_type::PastedType;
use super::ty::{Scheme, Type};

#[derive(Clone, Copy)]
pub struct TypePaster<'a> {
    display: TypeDisplay<'a>,
}

impl<'a> TypePaster<'a> {
    pub fn new(display: &TypeDisplay<'a>) -> Self {
        Self {
            display: display.with_text(TextSpelling::Representation),
        }
    }

    pub fn paste(&self, pasted: &Type) -> PastedType {
        PastedType::new(self.display.show(pasted))
    }

    pub fn paste_scheme(&self, pasted: &Scheme) -> PastedType {
        PastedType::new(self.display.scheme(pasted))
    }
}
