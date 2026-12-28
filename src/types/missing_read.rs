use rustc_hash::FxHashSet;

use super::display::TypeDisplay;
use super::passing::ParameterNames;
use super::pasted_type::SuggestedType;
use super::ty::Type;

pub(super) enum MissingRead {
    Open(String),
    Known(SuggestedType),
}

impl MissingRead {
    const FIRST_OPEN_READ: char = 'r';

    pub(super) fn of(read: &Type, display: &TypeDisplay, taken: &FxHashSet<&str>) -> Self {
        match read {
            Type::Var(_) => Self::Open(ParameterNames::first_free_from(
                Self::FIRST_OPEN_READ,
                taken,
            )),
            known => Self::Known(SuggestedType::of(display, known)),
        }
    }
}
