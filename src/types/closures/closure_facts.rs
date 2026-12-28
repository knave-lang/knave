use super::capture_mode::CaptureMode;
use super::captures_of_results::CapturesOfResults;
use super::first_captures::FirstCaptures;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::ClosureKind;
use crate::types::copy::Copying;

#[derive(Clone, Debug, Default)]
pub struct ClosureFacts {
    pub moved_captures: Vec<(BindingId, Span)>,
    pub kind_when_taken: ClosureKind,
    pub taken_captures: Copying,
    pub changed_capture: Option<(BindingId, Span)>,
    pub capture_mode: CaptureMode,
    captures: Option<Box<CaptureFacts>>,
}

#[derive(Clone, Debug, Default)]
pub struct CaptureFacts {
    pub copied: Vec<BindingId>,
    pub of_results: CapturesOfResults,
}

impl ClosureFacts {
    pub fn is_move(&self) -> bool {
        self.capture_mode == CaptureMode::ByMove
    }

    pub fn first_moved_capture(&self) -> Option<(BindingId, Span)> {
        self.moved_captures.first().copied()
    }

    pub fn moved_capture_bindings(&self) -> Vec<BindingId> {
        self.moved_captures
            .iter()
            .map(|(binding, _)| *binding)
            .collect()
    }

    pub fn capture_behind(&self, kind: ClosureKind) -> Option<BindingId> {
        let changed = self.changed_capture.map(|(binding, _)| binding);
        let moved = self.first_moved_capture().map(|(binding, _)| binding);
        FirstCaptures::new(changed, moved).behind(kind)
    }

    pub fn copied_captures(&self) -> &[BindingId] {
        self.captures
            .as_deref()
            .map_or(&[], |captures| &captures.copied)
    }

    pub fn captures_of_results(&self) -> &CapturesOfResults {
        static NONE: CapturesOfResults = CapturesOfResults::NONE;
        self.captures
            .as_deref()
            .map_or(&NONE, |captures| &captures.of_results)
    }

    pub fn captures_mut(&mut self) -> &mut CaptureFacts {
        self.captures.get_or_insert_with(Box::default)
    }
}
