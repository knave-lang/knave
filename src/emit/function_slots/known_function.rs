use super::slot_signature::SlotSignature;
use crate::types::Type;

#[derive(Clone, Default)]
pub(super) struct KnownFunction {
    signature: Option<Type>,
    origin: Option<Vec<Type>>,
    is_called: bool,
}

impl From<SlotSignature> for KnownFunction {
    fn from(signature: SlotSignature) -> Self {
        Self {
            signature: Some(signature.into_type()),
            ..Self::default()
        }
    }
}

impl KnownFunction {
    pub(super) fn returned_for(arguments: Vec<Type>) -> Self {
        Self {
            origin: Some(arguments),
            ..Self::default()
        }
    }

    pub(super) fn called() -> Self {
        Self {
            is_called: true,
            ..Self::default()
        }
    }

    pub(super) fn before_a_call(&self) -> Self {
        Self {
            is_called: false,
            ..self.clone()
        }
    }

    pub(super) fn learn(&mut self, other: Self) {
        self.signature = self.signature.take().or(other.signature);
        self.origin = self.origin.take().or(other.origin);
        self.is_called |= other.is_called;
    }

    pub(super) fn signature(&self) -> Option<&Type> {
        self.signature.as_ref()
    }

    pub(super) fn origin(&self) -> Option<&[Type]> {
        self.origin.as_deref()
    }

    pub(super) fn is_called(&self) -> bool {
        self.is_called
    }
}
