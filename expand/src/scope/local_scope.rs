use super::numbered_scope::Scope;

#[derive(Clone, Copy)]
pub struct LocalScope {
    scope: Scope,
}

impl LocalScope {
    pub(super) fn made_as_local(scope: Scope) -> Self {
        Self { scope }
    }
}

impl From<LocalScope> for Scope {
    fn from(local: LocalScope) -> Self {
        local.scope
    }
}
