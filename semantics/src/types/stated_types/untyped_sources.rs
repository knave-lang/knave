use super::local_source::LocalSource;
use crate::core::BindingId;
use crate::types::typed::{TypedBinder, TypedExpr};

pub type LetRule<'r> = dyn Fn(&TypedBinder, &TypedExpr) -> bool + 'r;

pub trait UntypedSources {
    fn source(
        &self,
        local: BindingId,
        let_states_its_type: &LetRule<'_>,
    ) -> Option<LocalSource<'_>>;
}
