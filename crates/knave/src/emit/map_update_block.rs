use super::fragment::{Code, Fragment};
use super::try_scope::TryScope;
use super::types::RustTypes;
use super::update_argument::UpdateArgument;
use crate::types::{Type, TypedLambda};

pub(super) enum UpdateFunction<'l> {
    Inlined(&'l TypedLambda, Option<TryScope>),
    Called(UpdateArgument),
}

impl<'l> UpdateFunction<'l> {
    pub(super) fn inlined(lambda: &'l TypedLambda, ty: &Type, types: &RustTypes) -> Self {
        Self::Inlined(lambda, TryScope::of(lambda, ty, types))
    }

    fn argument(&self) -> Option<&UpdateArgument> {
        match self {
            Self::Inlined(..) => None,
            Self::Called(called) => Some(called),
        }
    }
}

pub(super) struct UpdatedEntry<'l> {
    pub key: UpdateArgument,
    pub function: UpdateFunction<'l>,
    pub default: UpdateArgument,
}

pub(super) struct AppliedUpdate {
    pub removed_binding: String,
    pub updated: Code,
}

pub(super) struct MapUpdateBlock<'l> {
    map_name: String,
    map: Code,
    entry: UpdatedEntry<'l>,
}

impl<'l> MapUpdateBlock<'l> {
    pub(super) fn new(map_name: String, map: Code, entry: UpdatedEntry<'l>) -> Self {
        Self {
            map_name,
            map,
            entry,
        }
    }

    pub(super) fn code(&self, applied: &AppliedUpdate) -> Code {
        let mut inner = self.map_binding();
        inner.extend(self.argument_bindings());
        inner.extend(self.removal(&applied.removed_binding));
        inner.extend(self.insertion(&applied.updated));
        inner.push(Fragment::Newline);
        inner.push(Fragment::Text(self.map_name.clone()));
        Code::block(Fragment::braced(inner))
    }

    fn map_binding(&self) -> Vec<Fragment> {
        let mut binding = vec![
            Fragment::Newline,
            Fragment::Text(format!("let mut {} = ", self.map_name)),
        ];
        binding.extend(self.map.fragments.clone());
        binding.push(Fragment::Text(";".to_string()));
        binding
    }

    fn removal(&self, removed_binding: &str) -> Vec<Fragment> {
        let mut removal = vec![
            Fragment::Newline,
            Fragment::Text(format!(
                "let {removed_binding} = {}.remove(&",
                self.map_name
            )),
        ];
        removal.extend(self.entry.key.usage().fragments);
        removal.push(Fragment::Text(").unwrap_or(".to_string()));
        removal.extend(self.entry.default.usage().fragments);
        removal.push(Fragment::Text(");".to_string()));
        removal
    }

    fn insertion(&self, updated: &Code) -> Vec<Fragment> {
        let mut insertion = vec![
            Fragment::Newline,
            Fragment::Text(format!("{}.insert(", self.map_name)),
        ];
        insertion.extend(self.entry.key.usage().fragments);
        insertion.push(Fragment::Text(", ".to_string()));
        insertion.extend(updated.fragments.clone());
        insertion.push(Fragment::Text(");".to_string()));
        insertion
    }

    fn argument_bindings(&self) -> Vec<Fragment> {
        let entry = &self.entry;
        [
            Some(&entry.key),
            entry.function.argument(),
            Some(&entry.default),
        ]
        .into_iter()
        .flatten()
        .flat_map(UpdateArgument::binding)
        .collect()
    }
}
