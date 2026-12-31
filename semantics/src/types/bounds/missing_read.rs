use rustc_hash::FxHashSet;

use crate::types::passing::ParameterNames;
use crate::types::ty::{SuggestedType, Type, TypeDisplay};

pub(in crate::types) enum MissingRead {
    Open(String),
    Known(SuggestedType),
}

impl MissingRead {
    const FIRST_OPEN_READ: char = 'r';

    pub(in crate::types) fn of(
        read: &Type,
        display: &TypeDisplay,
        taken: &FxHashSet<&str>,
    ) -> Self {
        match read {
            Type::Var(_) => Self::Open(ParameterNames::first_free_from(
                Self::FIRST_OPEN_READ,
                taken,
            )),
            known => Self::Known(SuggestedType::of(display, known)),
        }
    }
}
