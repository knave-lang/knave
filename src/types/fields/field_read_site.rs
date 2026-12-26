use crate::diagnostic::Label;
use crate::source::Span;

pub(in crate::types) struct FieldReadSite {
    definition: Span,
    read: Option<Span>,
}

impl FieldReadSite {
    pub(in crate::types) fn new(definition: Span, read: Option<Span>) -> Self {
        Self { definition, read }
    }

    pub(in crate::types) fn label(&self) -> Label {
        Self::read_label(self.read.unwrap_or(self.definition))
    }

    pub(in crate::types) fn written_read_label(&self) -> Option<Label> {
        self.read.map(Self::read_label)
    }

    fn read_label(span: Span) -> Label {
        Label::new(span, "this read goes through the `has` bound")
    }
}
