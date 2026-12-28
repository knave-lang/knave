use super::expr::{Expr, KeyedPath, PathStep};
use crate::source::Span;

impl KeyedPath {
    pub fn arguments(&self) -> Vec<&Expr> {
        std::iter::once(self.value.as_ref())
            .chain(self.keys())
            .chain(std::iter::once(self.item.as_ref()))
            .collect()
    }

    pub fn keys(&self) -> impl Iterator<Item = &Expr> {
        self.steps.iter().filter_map(PathStep::key)
    }

    pub fn written(&self, mut write: impl FnMut(&Expr) -> String) -> Vec<String> {
        let mut parts = vec![write(&self.value)];
        parts.extend(self.steps.iter().map(|step| step.written(&mut write)));
        parts.push(write(&self.item));
        parts
    }

    pub fn leading_keys(&self) -> usize {
        self.steps.iter().map_while(PathStep::key).count()
    }

    pub fn names_the_whole_place(&self) -> bool {
        self.steps.is_empty()
    }

    pub fn keys_and_item(&self) -> Vec<Expr> {
        self.keys()
            .chain(std::iter::once(self.item.as_ref()))
            .cloned()
            .collect()
    }
}

impl PathStep {
    pub fn key(&self) -> Option<&Expr> {
        match self {
            Self::Key(key) => Some(key),
            Self::Field(_) => None,
        }
    }

    fn written(&self, write_key: impl FnOnce(&Expr) -> String) -> String {
        match self {
            Self::Field(label) => label.spelled(&label.name),
            Self::Key(key) => write_key(key),
        }
    }

    pub fn span(&self) -> Span {
        match self {
            Self::Key(key) => key.span(),
            Self::Field(label) => label.span,
        }
    }
}
