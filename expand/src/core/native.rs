use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Native {
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    name: Rc<str>,
}

impl Native {
    pub const CLAUSE: &str = "native";

    pub fn named(name: &str) -> Self {
        Self { name: name.into() }
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}
