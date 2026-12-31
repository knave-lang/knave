use super::saved_key::SavedKey;
use super::saved_namespace::SavedNamespace;
use super::tagged_text::TaggedText;
use crate::core::Namespace;

#[derive(Clone, Copy)]
pub(super) struct NameKey<'a>(TaggedText<'a>);

impl<'a> NameKey<'a> {
    pub(super) fn new(name: &'a str, namespace: Namespace) -> Self {
        Self(TaggedText::new(name, SavedNamespace::of(namespace).code()))
    }
}

impl<'a> SavedKey<'a> for NameKey<'a> {
    fn tagged(self) -> TaggedText<'a> {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::NameKey;
    use crate::core::Namespace;
    use crate::scope::saved_key::SavedKey;

    #[test]
    fn the_namespace_changes_the_hash() {
        let value = NameKey::new("map", Namespace::Value).tagged().hash();
        let type_name = NameKey::new("map", Namespace::Type).tagged().hash();
        assert_ne!(value, type_name);
    }
}
