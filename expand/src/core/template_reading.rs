use super::template::ParsedTemplate;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TemplateReading {
    Tree,
    Text,
}

impl TemplateReading {
    pub(super) fn of(template: &ParsedTemplate, clause: &ParsedTemplate) -> Self {
        if Self::parses(template) && Self::parses(clause) {
            Self::Tree
        } else {
            Self::Text
        }
    }

    pub(super) fn parses(template: &ParsedTemplate) -> bool {
        template.operation().expression().is_ok()
    }

    pub(super) fn calls(self, template: &ParsedTemplate) -> bool {
        let operation = template.operation();
        match self {
            Self::Tree => operation.calls(),
            Self::Text => operation.text().calls(),
        }
    }

    pub(super) fn is_pure(self, template: &ParsedTemplate) -> bool {
        let operation = template.operation();
        match self {
            Self::Tree => operation.is_pure(),
            Self::Text => operation.text().is_pure(),
        }
    }
}
