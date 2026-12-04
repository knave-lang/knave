use super::saved_key::SavedKey;
use super::saved_namespace::SavedNamespace;
use super::text_hash::TextHash;
use crate::core::Namespace;

#[derive(Clone, Copy)]
pub(super) struct NameKey<'a> {
    name: &'a str,
    namespace: Namespace,
    hash: TextHash,
}

impl<'a> NameKey<'a> {
    pub(super) fn new(name: &'a str, namespace: Namespace) -> Self {
        Self {
            name,
            namespace,
            hash: TextHash::of(name, SavedNamespace::of(namespace).code()),
        }
    }
}

impl<'a> SavedKey<'a> for NameKey<'a> {
    fn text(self) -> &'a str {
        self.name
    }

    fn tag(self) -> u32 {
        SavedNamespace::of(self.namespace).code()
    }

    fn hash(self) -> TextHash {
        self.hash
    }
}

#[cfg(test)]
mod tests {
    use super::NameKey;
    use crate::core::Namespace;

    #[test]
    fn the_namespace_changes_the_hash() {
        let value = NameKey::new("map", Namespace::Value).hash;
        let type_name = NameKey::new("map", Namespace::Type).hash;
        assert_ne!(value, type_name);
    }
}
