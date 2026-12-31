use crate::core::BindingId;
use crate::source::Span;
use crate::types::bounds::{BoundOrigin, BoundOrigins};
use crate::types::forms::capabilities::Obligations;
use crate::types::ty::Type;

pub(in crate::types) trait CopyDemands: Obligations {
    fn copied_again_at(&self, binding: BindingId) -> Option<Span>;

    fn require_copy_when_copied_again(&mut self, binding: BindingId, ty: &Type) {
        if let Some(copied_again) = self.copied_again_at(binding) {
            self.require_copy(ty, BoundOrigins::of(BoundOrigin::CopiedAgain(copied_again)));
        }
    }
}
