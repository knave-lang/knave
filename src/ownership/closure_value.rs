use std::rc::Rc;

use crate::core::BindingId;
use crate::types::ClosureKind;

pub(super) struct ClosureValue {
    pub kind: ClosureKind,
    pub capture: Option<BindingId>,
    pub returned: Option<Rc<ClosureValue>>,
}
