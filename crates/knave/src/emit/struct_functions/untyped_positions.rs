use crate::core::BlockTemplate;
use crate::types::{TemplateBorrows, TypedExpr};

pub(super) struct UntypedPositions<'a> {
    templates: &'a TemplateBorrows,
}

impl<'a> UntypedPositions<'a> {
    pub(super) fn new(templates: &'a TemplateBorrows) -> Self {
        Self { templates }
    }

    pub(super) fn include(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.templates).read_template(callee, false, |template, _| {
            template.receives(position) || BlockTemplate::opens(template)
        })
    }
}
