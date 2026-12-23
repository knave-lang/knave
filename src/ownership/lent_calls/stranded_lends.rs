use rustc_hash::FxHashSet;

use super::lent_fields::LentFields;
use super::stranding::Stranding;
use crate::diagnostic::Diagnostic;
use crate::modules::ModuleSources;
use crate::ownership::lambda_address::LambdaAddress;
use crate::ownership::loans::LabeledSpans;
use crate::ownership::needs_ownership_problems::NeedsOwnershipProblems;
use crate::ownership::place_reads::PlaceReads;
use crate::types::{Type, TypedDefinition, TypedExpr, TypedExprKind, TypedProgram};

pub struct StrandedLends<'p> {
    program: &'p TypedProgram,
    fields: LentFields<'p>,
    field_passers: FxHashSet<LambdaAddress>,
}

impl<'p> StrandedLends<'p> {
    pub fn new(program: &'p TypedProgram, field_passers: FxHashSet<LambdaAddress>) -> Self {
        Self {
            program,
            fields: LentFields::new(program),
            field_passers,
        }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> Vec<Diagnostic> {
        let lending = self.lending_definitions(labeled);
        if lending.is_empty() {
            return Vec::new();
        }
        let stranding = Stranding::new(self.program, &self.fields);
        (lending.into_iter())
            .flat_map(|definition| stranding.within(definition).arguments)
            .map(|argument| self.report(argument))
            .collect()
    }

    fn lending_definitions(&self, labeled: &LabeledSpans) -> Vec<&'p TypedDefinition> {
        (self.program.modules.iter())
            .filter(|module| !ModuleSources::is_prelude(&module.path))
            .flat_map(|module| &module.definitions)
            .filter(|definition| self.may_pass_a_field(definition))
            .filter(|definition| !labeled.are_within(definition.span))
            .collect()
    }

    fn may_pass_a_field(&self, definition: &TypedDefinition) -> bool {
        match &definition.value.kind {
            TypedExprKind::Fn(lambda) => self.field_passers.contains(&LambdaAddress::of(lambda)),
            _ => definition.value.lambda_value().is_some(),
        }
    }

    fn report(&self, argument: &TypedExpr) -> Diagnostic {
        let reads = PlaceReads::new(&self.program.bindings);
        if matches!(argument.ty.referent(), Type::Primitive(primitive) if primitive.is_text()) {
            NeedsOwnershipProblems::needs_owned_text(&reads.lent_text(argument))
        } else {
            NeedsOwnershipProblems::needs_ownership(argument.span)
        }
    }
}
