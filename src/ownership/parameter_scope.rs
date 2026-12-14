use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::ClosureKind;

pub struct ParameterScope<'k> {
    owner_depths: FxHashMap<BindingId, usize>,
    lambda_kinds: Vec<ClosureKind>,
    settled: &'k mut FxHashMap<BindingId, ClosureKind>,
}

impl<'k> ParameterScope<'k> {
    pub fn new(settled: &'k mut FxHashMap<BindingId, ClosureKind>) -> Self {
        Self {
            owner_depths: FxHashMap::default(),
            lambda_kinds: Vec::new(),
            settled,
        }
    }

    pub fn enter(&mut self, parameters: &[BindingId], runs_as: ClosureKind) {
        self.lambda_kinds.push(runs_as);
        for parameter in parameters {
            self.bind(*parameter);
        }
    }

    pub fn leave(
        &mut self,
        parameters: &[BindingId],
        inferred_kind: impl Fn(BindingId) -> Option<ClosureKind>,
    ) {
        for parameter in parameters {
            if let Some(kind) = inferred_kind(*parameter) {
                self.settle(*parameter, kind);
            }
            self.unbind(*parameter);
        }
        self.lambda_kinds.pop();
    }

    pub fn bind(&mut self, binding: BindingId) {
        self.owner_depths.insert(binding, self.lambda_kinds.len());
    }

    pub fn unbind(&mut self, binding: BindingId) {
        self.owner_depths.remove(&binding);
    }

    pub fn contains(&self, binding: BindingId) -> bool {
        self.owner_depths.contains_key(&binding)
    }

    pub fn nested_kind(&self, binding: BindingId) -> Option<ClosureKind> {
        let owner_depth = *self.owner_depths.get(&binding)?;
        let called_inside_a_nested_lambda = owner_depth < self.lambda_kinds.len();
        called_inside_a_nested_lambda
            .then(|| self.lambda_kinds.last().copied())
            .flatten()
    }

    fn settle(&mut self, parameter: BindingId, kind: ClosureKind) {
        let current = self.settled.entry(parameter).or_insert(ClosureKind::Fn);
        *current = (*current).max(kind);
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::ParameterScope;
    use crate::core::BindingId;
    use crate::types::ClosureKind;

    struct ScopeFixture {
        settled: FxHashMap<BindingId, ClosureKind>,
    }

    impl ScopeFixture {
        const OUTER: BindingId = BindingId::from_index(1);
        const INNER: BindingId = BindingId::from_index(2);

        fn new() -> Self {
            Self {
                settled: FxHashMap::default(),
            }
        }

        fn nested_scope(&mut self) -> ParameterScope<'_> {
            let mut scope = ParameterScope::new(&mut self.settled);
            scope.enter(&[Self::OUTER], ClosureKind::FnOnce);
            scope.enter(&[Self::INNER], ClosureKind::FnMut);
            scope
        }
    }

    #[test]
    fn a_parameter_called_in_its_own_lambda_needs_no_nested_kind() {
        let mut fixture = ScopeFixture::new();
        let scope = fixture.nested_scope();
        assert_eq!(scope.nested_kind(ScopeFixture::INNER), None);
    }

    #[test]
    fn a_parameter_called_in_a_nested_lambda_needs_the_innermost_lambda_kind() {
        let mut fixture = ScopeFixture::new();
        let scope = fixture.nested_scope();
        assert_eq!(
            scope.nested_kind(ScopeFixture::OUTER),
            Some(ClosureKind::FnMut)
        );
    }

    #[test]
    fn leaving_a_lambda_drops_its_parameters() {
        let mut fixture = ScopeFixture::new();
        let mut scope = fixture.nested_scope();
        scope.leave(&[ScopeFixture::INNER], |_| None);
        assert!(!scope.contains(ScopeFixture::INNER));
        assert_eq!(scope.nested_kind(ScopeFixture::OUTER), None);
    }

    #[test]
    fn leaving_a_lambda_settles_its_inferred_parameter_kinds() {
        let mut fixture = ScopeFixture::new();
        let mut scope = fixture.nested_scope();
        scope.leave(&[ScopeFixture::INNER], |_| Some(ClosureKind::FnMut));
        assert_eq!(fixture.settled[&ScopeFixture::INNER], ClosureKind::FnMut);
    }

    #[test]
    fn leaving_a_lambda_keeps_a_parameter_with_no_inferred_kind_unsettled() {
        let mut fixture = ScopeFixture::new();
        let mut scope = fixture.nested_scope();
        scope.leave(&[ScopeFixture::INNER], |_| None);
        assert!(!fixture.settled.contains_key(&ScopeFixture::INNER));
    }

    #[test]
    fn settling_keeps_the_strongest_kind() {
        let mut fixture = ScopeFixture::new();
        let mut scope = fixture.nested_scope();
        scope.settle(ScopeFixture::OUTER, ClosureKind::FnOnce);
        scope.settle(ScopeFixture::OUTER, ClosureKind::FnMut);
        assert_eq!(fixture.settled[&ScopeFixture::OUTER], ClosureKind::FnOnce);
    }
}
