use super::lifetime_scope::LifetimeScope;
use super::result_borrow::ResultBorrow;
use super::type_position::TypePosition;
use crate::emit::fresh_lifetimes::FreshLifetimes;
use crate::types::ClosureKind;

pub(in crate::emit) struct FunctionPlace {
    position: TypePosition,
    borrow: ResultBorrow,
    inherited: Option<String>,
    taken: Vec<String>,
}

impl FunctionPlace {
    pub(super) fn new(position: TypePosition, borrow: ResultBorrow, scope: &LifetimeScope) -> Self {
        let inherits = position == TypePosition::Signature || borrow == ResultBorrow::Outside;
        Self {
            position,
            borrow,
            inherited: inherits.then(|| position.elided_name(scope)).flatten(),
            taken: Self::taken_names(scope),
        }
    }

    pub(in crate::emit) fn binder(&self, taken_around: &[String]) -> Option<String> {
        let needs_binder =
            self.inherited.is_none() && self.borrow == ResultBorrow::SeveralParameters;
        needs_binder
            .then(|| FreshLifetimes::unused_name(&[self.taken.as_slice(), taken_around].concat()))
    }

    pub(in crate::emit) fn keyword(&self, kind: ClosureKind, quantifier: &str) -> String {
        match self.position {
            TypePosition::Signature | TypePosition::StaticResult => {
                format!("impl {quantifier}{}", kind.keyword())
            }
            TypePosition::Value => format!("{quantifier}fn"),
        }
    }

    pub(in crate::emit) fn inside(self, binder: Option<String>) -> LifetimeScope {
        LifetimeScope {
            elided: self.inherited.or(binder),
            reserved: self.taken,
            ..LifetimeScope::default()
        }
    }

    fn taken_names(scope: &LifetimeScope) -> Vec<String> {
        let written = scope.names.taken().chain(&scope.elided);
        let mut taken: Vec<String> = written.chain(&scope.reserved).cloned().collect();
        taken.extend(scope.hidden.taken());
        taken
    }
}
