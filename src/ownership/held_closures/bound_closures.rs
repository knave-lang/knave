use super::held_types::HeldTypes;
use super::parameter_kinds::ParameterKinds;
use crate::core::BindingId;
use crate::ownership::parameter_passes::ParameterPasses;
use crate::types::Type;

pub(in crate::ownership) struct BoundClosures<'k> {
    held: &'k HeldTypes,
    passes: &'k ParameterPasses,
    parameters: &'k ParameterKinds,
}

impl<'k> BoundClosures<'k> {
    pub(in crate::ownership) fn new(
        held: &'k HeldTypes,
        passes: &'k ParameterPasses,
        parameters: &'k ParameterKinds,
    ) -> Self {
        Self {
            held,
            passes,
            parameters,
        }
    }

    pub(super) fn held_type(&self, binding: BindingId) -> Option<&'k Type> {
        self.held.get(binding)
    }

    pub(super) fn is_kept(&self, binding: BindingId) -> bool {
        let kept_limit = self.parameters.kept_limit(binding);
        (self.passes.carried()).is_moved(self.passes.origin(binding), kept_limit)
    }
}
