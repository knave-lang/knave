use super::ty::GenericParam;
use super::unifier::Unifier;

pub(super) struct BoundArguments<'a> {
    unifier: &'a Unifier,
}

impl<'a> BoundArguments<'a> {
    pub(super) fn new(unifier: &'a Unifier) -> Self {
        Self { unifier }
    }

    pub(super) fn resolve(&self, params: &mut [GenericParam]) {
        for bound in params.iter_mut().flat_map(|param| &mut param.bounds) {
            if let Some(argument) = &mut bound.argument {
                *argument = self.unifier.resolve(argument);
            }
        }
    }
}
