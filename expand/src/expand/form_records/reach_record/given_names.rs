use std::rc::Rc;

use super::written_names::WrittenNames;

pub(in crate::expand) struct GivenNames {
    pub(in crate::expand) claimed: ClaimedNames,
    pub(in crate::expand) fields: GivenFields,
    pub(in crate::expand) cases: Vec<Rc<str>>,
}

pub(in crate::expand) enum ClaimedNames {
    Known(WrittenNames),
    Guessed(Vec<Rc<str>>),
}

pub(in crate::expand) enum GivenFields {
    None,
    AtLeast(Vec<Rc<str>>),
}
