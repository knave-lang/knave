use std::rc::Rc;

use super::{BoundField, Keyword, MapOperation, PairPosition};
use crate::mangle::NameMangler;
use crate::source::Span;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FieldLabel {
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub name: Rc<str>,
    pub span: Span,
    pub spelling: FieldSpelling,
}

impl FieldLabel {
    pub fn spelled(&self, field_name: &str) -> String {
        match self.spelling {
            FieldSpelling::Pair(position) => MapOperation::from(position).keyword().to_string(),
            FieldSpelling::Bare => field_name.to_string(),
            FieldSpelling::Keyword => format!("{}{field_name}", Keyword::MARKER),
        }
    }

    pub fn rust_name(&self) -> String {
        match self.spelling {
            FieldSpelling::Pair(_) => self.name.to_string(),
            FieldSpelling::Bare | FieldSpelling::Keyword => NameMangler::value(&self.name),
        }
    }
}

impl From<&BoundField> for FieldLabel {
    fn from(field: &BoundField) -> Self {
        Self {
            name: Rc::clone(&field.name),
            span: field.span,
            spelling: FieldSpelling::Keyword,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FieldSpelling {
    Bare,
    Keyword,
    Pair(PairPosition),
}

#[cfg(test)]
mod tests {
    use super::{FieldLabel, FieldSpelling};
    use crate::core::PairPosition;
    use crate::source::{SourceId, Span};

    struct LabelFixture;

    impl LabelFixture {
        fn label(name: &str, spelling: FieldSpelling) -> FieldLabel {
            FieldLabel {
                name: name.into(),
                span: Span::new(SourceId::new(0), 0..0),
                spelling,
            }
        }
    }

    #[test]
    fn a_keyword_label_takes_the_mangled_name() {
        let label = LabelFixture::label("zip-code", FieldSpelling::Keyword);
        assert_eq!(label.rust_name(), "zip_code");
    }

    #[test]
    fn a_bare_label_takes_the_mangled_name() {
        let label = LabelFixture::label("zip-code", FieldSpelling::Bare);
        assert_eq!(label.rust_name(), "zip_code");
    }

    #[test]
    fn a_pair_label_keeps_its_name() {
        let label = LabelFixture::label("0", FieldSpelling::Pair(PairPosition::First));
        assert_eq!(label.rust_name(), "0");
    }
}
