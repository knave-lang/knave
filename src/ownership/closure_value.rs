use std::rc::Rc;

use super::given_kinds::GivenKinds;
use crate::core::BindingId;
use crate::types::ClosureKind;

pub(super) struct ClosureValue {
    pub kinds: GivenKinds,
    pub capture: Option<BindingId>,
    pub returned: Option<Rc<ClosureValue>>,
}

impl ClosureValue {
    pub(super) fn of(kind: ClosureKind) -> Self {
        Self {
            kinds: GivenKinds::always(kind),
            capture: None,
            returned: None,
        }
    }
}
