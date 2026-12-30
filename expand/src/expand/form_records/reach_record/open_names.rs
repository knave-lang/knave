use std::rc::Rc;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::expand::form_records::definition_reach::ReachNode;
use crate::source::Span;

#[derive(Default)]
pub struct OpenNames {
    pub(super) patterns: Vec<PatternName>,
    pub(super) importers: FxHashSet<ReachNode>,
}

pub struct PatternName {
    pub user: ReachNode,
    pub name: Rc<str>,
    pub binder: Option<BindingId>,
}

impl OpenNames {
    pub fn is_import(&self, form: Span) -> bool {
        self.importers.contains(&ReachNode::Form(form))
    }

    pub fn patterns(&self) -> &[PatternName] {
        &self.patterns
    }
}
