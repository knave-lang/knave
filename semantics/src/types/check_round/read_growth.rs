use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::source::Span;
use crate::types::field_copies::CopyPlan;
use crate::types::settled_read::SettledRead;

pub(in crate::types) enum ReadGrowth {
    Settled(FxHashMap<Span, SettledRead>),
    Copies(Rc<CopyPlan>),
}
