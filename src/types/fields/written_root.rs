use crate::core::{FieldLabel, FieldSpelling};

pub struct WrittenRoot {
    text: String,
}

impl WrittenRoot {
    pub fn named(name: &str) -> Self {
        Self {
            text: name.to_string(),
        }
    }

    pub fn borrowed(name: &str) -> Self {
        Self {
            text: format!("(ref {name})"),
        }
    }

    pub fn into_text(self) -> String {
        self.text
    }

    pub fn with_fields(self, path: &[&FieldLabel]) -> String {
        path.iter().fold(self.text, Self::field_text)
    }

    fn field_text(owner: String, label: &&FieldLabel) -> String {
        let field = label.spelled(&label.name);
        match label.spelling {
            FieldSpelling::Keyword | FieldSpelling::Pair(_) => format!("({field} {owner})"),
            FieldSpelling::Bare => format!("(field {owner} {field})"),
        }
    }
}
