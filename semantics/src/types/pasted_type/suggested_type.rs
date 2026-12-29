use super::PastedType;
use crate::types::display::TypeDisplay;
use crate::types::ty::Type;
use crate::types::type_paster::TypePaster;

#[derive(Clone)]
pub struct SuggestedType {
    pub shown: PastedType,
    pub written: PastedType,
}

impl SuggestedType {
    pub fn of(display: &TypeDisplay<'_>, suggested: &Type) -> Self {
        Self {
            shown: TypePaster::paste(display, suggested),
            written: TypePaster::paste_as_code(display, suggested),
        }
    }
}
