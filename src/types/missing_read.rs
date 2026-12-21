use rustc_hash::FxHashSet;

use super::display::TypeDisplay;
use super::passing::ParameterNames;
use super::pasted_type::PastedType;
use super::ty::Type;
use super::type_paster::TypePaster;

pub(super) enum MissingRead {
    Open(String),
    Known(PastedType),
}

impl MissingRead {
    const FIRST_OPEN_READ: char = 'r';

    pub(super) fn of(read: &Type, display: &TypeDisplay, taken: &FxHashSet<&str>) -> Self {
        match read {
            Type::Var(_) => Self::Open(ParameterNames::first_free_from(
                Self::FIRST_OPEN_READ,
                taken,
            )),
            known => Self::Known(TypePaster::new(display).paste(known)),
        }
    }
}
