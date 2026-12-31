use rustc_hash::FxHashSet;

use super::deferred_borrows::DeferredBorrows;
use super::reopened_position::ReopenedPosition;
use crate::diagnostic::Diagnostics;
use crate::source::Span;
use crate::types::collections::OpenWrite;
use crate::types::passing::ParameterCallRequest;
use crate::types::rounds::OpenAnnotations;
use crate::types::signatures::WrittenTypeRecords;
use crate::types::traits::ProjectionCheck;
use crate::types::ty::Type;
use crate::types::{PendingModeCheck, TypedConversion};

#[derive(Default)]
pub(in crate::types) struct DeferredDecisions {
    pub(in crate::types) borrows: DeferredBorrows,
    pub(in crate::types) open_writes: Vec<OpenWrite>,
    pub(in crate::types) unsettled_collections: Vec<(Type, Span)>,
    pub(in crate::types) reopened_positions: Vec<ReopenedPosition>,
    pub(in crate::types) label_requests: Vec<ParameterCallRequest>,
    pub(in crate::types) mode_checks: Vec<PendingModeCheck>,
    pub(in crate::types) conversions: Vec<TypedConversion>,
    pub(in crate::types) open_annotations: OpenAnnotations,
    pub(in crate::types) vector_bases: FxHashSet<Span>,
    pub(in crate::types) projection_check: ProjectionCheck,
}

impl DeferredDecisions {
    pub(in crate::types) fn written_records<'d>(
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
