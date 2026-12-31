use std::rc::Rc;

use super::text_program::site::Site;
use crate::core::BindingId;
use crate::types::GenericId;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SlotOwner {
    Parameter(BindingId),
    Result(BindingId),
    Local(BindingId),
    Field(BindingId, Rc<str>),
    Global(BindingId),
    ClosureResult(Site),
    TraitMethod(BindingId),
    Variable(Site, GenericId),
    Value(Site),
    Argument(Site),
    Query(Site),
    CallResult(Site),
    Written(Site),
    Branches(Site),
}

impl SlotOwner {
    const SHARED_VARIABLE: usize = 0;

    pub fn shared_text(call: Site) -> Self {
        Self::Variable(call, GenericId::new(Self::SHARED_VARIABLE))
    }

    pub fn is_variable(&self) -> bool {
        matches!(self, Self::Variable(..))
    }

    pub fn is_decided(&self) -> bool {
        matches!(
            self,
            Self::Parameter(_)
                | Self::Result(_)
                | Self::Local(_)
                | Self::Field(..)
                | Self::Global(_)
                | Self::ClosureResult(_)
        )
    }
}
