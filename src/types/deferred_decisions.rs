use super::key_borrow::KeyBorrow;
use super::open_write::OpenWrite;
use super::passing::ParameterCallRequest;
use super::pending::PendingBorrow;
use super::reopened_position::ReopenedPosition;
use super::ty::Type;
use super::{PendingModeCheck, TypedConversion};
use crate::source::Span;

#[derive(Default)]
pub(super) struct DeferredDecisions {
    pub(super) borrows: Vec<PendingBorrow>,
    pub(super) key_borrows: Vec<KeyBorrow>,
    pub(super) open_writes: Vec<OpenWrite>,
    pub(super) unsettled_collections: Vec<(Type, Span)>,
    pub(super) reopened_positions: Vec<ReopenedPosition>,
    pub(super) label_requests: Vec<ParameterCallRequest>,
    pub(super) mode_checks: Vec<PendingModeCheck>,
    pub(super) conversions: Vec<TypedConversion>,
}
