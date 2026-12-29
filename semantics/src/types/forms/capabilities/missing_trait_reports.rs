use crate::source::Span;
use crate::types::ty::{Bound, Type};

pub(in crate::types) trait MissingTraitReports {
    fn report_missing_trait(&mut self, bound: &Bound, implementor: &Type, span: Span);
}
