use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{Type, TypedExprKind, TypedProgram};

#[derive(Default)]
pub struct SettledParameters {
    viewed: FxHashSet<BindingId>,
    lent: FxHashSet<BindingId>,
}

impl SettledParameters {
    pub fn new(viewed: FxHashSet<BindingId>, lent: &FxHashSet<BindingId>) -> Self {
        let lent = lent.difference(&viewed).copied().collect();
        Self { viewed, lent }
    }

    pub fn beside_checked_views(&self, program: &TypedProgram) -> Self {
        let checked = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(&lambda.params),
                _ => None,
            })
            .flatten()
            .filter(|parameter| parameter.ty == Type::str_ref())
            .map(|parameter| parameter.binding);
        Self {
            viewed: self.viewed.iter().copied().chain(checked).collect(),
            lent: self.lent.clone(),
        }
    }

    pub fn viewed(&self) -> &FxHashSet<BindingId> {
        &self.viewed
    }

    pub fn views(&self, parameter: BindingId) -> bool {
        self.viewed.contains(&parameter)
    }

    pub fn lends(&self, parameter: BindingId) -> bool {
        self.lent.contains(&parameter)
    }
}
