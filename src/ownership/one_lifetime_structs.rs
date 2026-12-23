use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use super::signature_ties::SignatureTies;
use crate::core::BindingId;
use crate::types::{TypedExprKind, TypedLambda, TypedProgram, TypedStructExpr};

pub struct OneLifetimeStructs<'p> {
    program: &'p TypedProgram,
    built_by_a_named_signature: OnceCell<FxHashSet<BindingId>>,
}

impl<'p> OneLifetimeStructs<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            built_by_a_named_signature: OnceCell::new(),
        }
    }

    pub fn include(&self, structure: BindingId) -> bool {
        self.built_by_a_named_signature
            .get_or_init(|| self.with_a_named_signature())
            .contains(&structure)
    }

    fn with_a_named_signature(&self) -> FxHashSet<BindingId> {
        (self.program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| {
                let lambda = definition.value.lambda_value()?;
                let built = Self::struct_built_by(lambda)?;
                SignatureTies::of(self.program, definition, lambda)
                    .are_named()
                    .then_some(built)
            })
            .collect()
    }

    fn struct_built_by(lambda: &TypedLambda) -> Option<BindingId> {
        match lambda.body.tail()?.kind {
            TypedExprKind::Struct(TypedStructExpr::New(structure, _)) => Some(structure),
            _ => None,
        }
    }
}
