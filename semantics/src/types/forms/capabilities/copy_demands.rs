use super::Obligations;
use crate::core::BindingId;
use crate::types::bounds::{BoundOrigin, BoundOrigins};
use crate::types::copy::CopyingUse;
use crate::types::obligations::ObligationSite;
use crate::types::ty::Type;

pub(in crate::types) trait CopyDemands: Obligations {
    fn copying_use(&self, binding: BindingId) -> Option<CopyingUse>;

    fn require_copy_when_copied(&mut self, binding: BindingId, ty: &Type) {
        if let Some(copying) = self.copying_use(binding) {
            let site = ObligationSite {
                span: copying.span(),
            };
            self.require_copy(ty, BoundOrigins::of(BoundOrigin::Copied(copying)), site);
        }
    }
}
