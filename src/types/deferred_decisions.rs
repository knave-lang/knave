use rustc_hash::FxHashSet;

use super::deferred_borrows::DeferredBorrows;
use super::open_annotations::OpenAnnotations;
use super::open_write::OpenWrite;
use super::passing::ParameterCallRequest;
use super::projection_check::ProjectionCheck;
use super::reopened_position::ReopenedPosition;
use super::ty::Type;
use super::written_type_records::WrittenTypeRecords;
use super::{PendingModeCheck, TypedConversion};
use crate::diagnostic::Diagnostics;
use crate::source::Span;

#[derive(Default)]
pub(super) struct DeferredDecisions {
    pub(super) borrows: DeferredBorrows,
    pub(super) open_writes: Vec<OpenWrite>,
    pub(super) unsettled_collections: Vec<(Type, Span)>,
    pub(super) reopened_positions: Vec<ReopenedPosition>,
    pub(super) label_requests: Vec<ParameterCallRequest>,
    pub(super) mode_checks: Vec<PendingModeCheck>,
    pub(super) conversions: Vec<TypedConversion>,
    pub(super) open_annotations: OpenAnnotations,
    pub(super) vector_bases: FxHashSet<Span>,
    pub(super) projection_check: ProjectionCheck,
}

impl DeferredDecisions {
    pub(super) fn written_records<'d>(
        &'d mut self,
        diagnostics: &'d mut Diagnostics,
    ) -> WrittenTypeRecords<'d> {
        WrittenTypeRecords {
            projection_check: &mut self.projection_check,
            diagnostics,
            reads: self.open_annotations.reads_mut(),
        }
    }
}
