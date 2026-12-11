use std::rc::Rc;

use crate::core::{BindingId, Expr, FieldLabel, VariantInfo};
use crate::types::checker::TypeChecker;
use crate::types::forms::VariantSites;
use crate::types::ty::Type;
use crate::types::variant_site::VariantSite;

impl VariantSites for TypeChecker {
    fn variant_site(&mut self, binding: BindingId, expected: Option<&Type>) -> VariantSite {
        self.variant_candidates().variant_site(binding, expected)
    }

    fn is_result_ok(&self, info: VariantInfo) -> bool {
        self.declarations
            .types()
            .enums
            .variant_shape(info)
            .is_result_ok()
    }

    fn field_labels(
        &self,
        info: VariantInfo,
        given: &[(FieldLabel, Expr)],
    ) -> Option<Vec<Rc<str>>> {
        self.declarations
            .types()
            .enums
            .variant_shape(info)
            .field_labels(given)
    }
}
