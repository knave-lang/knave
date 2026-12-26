use super::binding_closures::BindingClosures;
use super::parameter_kinds::ParameterKinds;
use crate::core::BindingId;
use crate::ownership::parameter_passes::ParameterPasses;
use crate::types::Type;

pub(in crate::ownership) struct BoundClosures<'k> {
    bindings: &'k BindingClosures,
    passes: &'k ParameterPasses,
    parameters: &'k ParameterKinds,
}

impl<'k> BoundClosures<'k> {
    pub(in crate::ownership) fn new(
        bindings: &'k BindingClosures,
        passes: &'k ParameterPasses,
        parameters: &'k ParameterKinds,
    ) -> Self {
        Self {
            bindings,
            passes,
            parameters,
        }
    }

    pub(super) fn held_type(&self, binding: BindingId) -> Option<&'k Type> {
        self.bindings.held_by(binding)
    }

    pub(super) fn is_kept(&self, binding: BindingId) -> bool {
        let kept_limit = self.parameters.kept_limit(binding);
        (self.passes.carried()).is_moved(self.passes.origin(binding), kept_limit)
    }
}
