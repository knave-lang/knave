use std::rc::Rc;

use crate::core::{BindingId, Expr, FieldLabel, VariantInfo};
use crate::types::expectation::Expectation;
use crate::types::variant_site::VariantSite;

pub(in crate::types) trait VariantSites {
    fn variant_site(&mut self, binding: BindingId, hint: Option<&Expectation>) -> VariantSite;
    fn is_result_ok(&self, info: VariantInfo) -> bool;
    fn field_labels(&self, info: VariantInfo, given: &[(FieldLabel, Expr)])
    -> Option<Vec<Rc<str>>>;
}
