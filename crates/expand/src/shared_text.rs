use std::fmt;
use std::rc::Rc;

use serde::de::{Deserializer, Visitor};

pub struct SharedText;

impl SharedText {
    pub fn decode<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Rc<str>, D::Error> {
        deserializer.deserialize_str(SharedTextVisitor)
    }

    pub fn decode_optional<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Rc<str>>, D::Error> {
        deserializer.deserialize_option(OptionalSharedTextVisitor)
    }
}

struct SharedTextVisitor;

impl Visitor<'_> for SharedTextVisitor {
    type Value = Rc<str>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a string")
    }

    fn visit_str<E>(self, text: &str) -> Result<Rc<str>, E> {
        Ok(Rc::from(text))
    }
}

struct OptionalSharedTextVisitor;

impl<'de> Visitor<'de> for OptionalSharedTextVisitor {
    type Value = Option<Rc<str>>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an optional string")
    }

    fn visit_none<E>(self) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        SharedText::decode(deserializer).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::SharedText;

    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct SavedNote {
        #[serde(deserialize_with = "SharedText::decode")]
        title: Rc<str>,
        #[serde(deserialize_with = "SharedText::decode_optional")]
        remark: Option<Rc<str>>,
    }

    struct SavedNoteFixture;

    impl SavedNoteFixture {
        fn reloaded(note: &SavedNote) -> SavedNote {
            let bytes = postcard::to_allocvec(note).expect("a note saves");
            postcard::from_bytes(&bytes).expect("a note loads")
        }
    }

    #[test]
    fn a_saved_note_with_a_remark_loads_as_written() {
        let note = SavedNote {
            title: Rc::from("plums"),
            remark: Some(Rc::from("ripe")),
        };
        assert_eq!(SavedNoteFixture::reloaded(&note), note);
    }

    #[test]
    fn a_saved_note_without_a_remark_loads_as_written() {
        let note = SavedNote {
            title: Rc::from("pears"),
            remark: None,
        };
        assert_eq!(SavedNoteFixture::reloaded(&note), note);
    }
}
