use super::kept_argument::KeptArgument;
use crate::core::BindingId;
use crate::source::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StoragePlace {
    Local(BindingId),
    Temporary {
        argument: Option<KeptArgument>,
        span: Span,
    },
}
