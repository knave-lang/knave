use super::scope_ending::ScopeEnding;
use crate::ownership::loans::outlived_binder::OutlivedBinder;

#[derive(Default)]
pub struct RecordedScopes<'w> {
    pub outlived_binders: Vec<OutlivedBinder<'w>>,
    pub endings: Vec<ScopeEnding<'w>>,
}
