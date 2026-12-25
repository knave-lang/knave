use super::borrow_holding_types::BorrowHoldingTypes;
use crate::core::BindingId;
use crate::ownership::declared_lifetimes::DeclaredLifetimes;
use crate::types::{CopyRules, Pipelines, Type, TypedProgram};

pub struct ReadableParts<'t, 'p> {
    program: &'p TypedProgram,
    holding: &'t BorrowHoldingTypes<'p>,
    pipelines: Pipelines<'p>,
    lifetimes: DeclaredLifetimes<'p>,
    copy: CopyRules<'p>,
}

impl<'t, 'p> ReadableParts<'t, 'p> {
    pub fn new(program: &'p TypedProgram, holding: &'t BorrowHoldingTypes<'p>) -> Self {
        Self {
            program,
            holding,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            lifetimes: DeclaredLifetimes::new(program),
            copy: CopyRules::new(&program.declarations, &program.generics),
        }
    }

    pub fn are_several_in(&self, ty: &Type) -> bool {
        self.count(ty) > 1
    }

    fn count(&self, ty: &Type) -> usize {
        match ty {
            _ if !self.holding.include(ty) => usize::from(self.is_readable(ty)),
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.count(inner).max(1),
            Type::Named(name, arguments) if !self.pipelines.is_pipeline(ty) => {
                let in_arguments: usize =
                    arguments.iter().map(|argument| self.count(argument)).sum();
                self.declared_parts(*name) + in_arguments
            }
            _ => 1,
        }
    }

    fn is_readable(&self, ty: &Type) -> bool {
        self.holding.include(ty) || !self.copy.is_copy(ty)
    }

    fn declared_parts(&self, name: BindingId) -> usize {
        self.lifetimes
            .count(name)
            .max(self.fields_beside_the_first(name))
            .max(self.payloads_without_a_variable(name))
    }

    fn fields_beside_the_first(&self, name: BindingId) -> usize {
        let structs = self.program.declarations.types().structs();
        (structs.get(name)).map_or(0, |found| found.fields.len().saturating_sub(1))
    }

    fn payloads_without_a_variable(&self, name: BindingId) -> usize {
        let enums = self.program.declarations.types().enums();
        enums.get(name).map_or(0, |found| {
            (found.payload_types())
                .filter(|payload| !matches!(payload, Type::Generic(_)) && self.is_readable(payload))
                .count()
        })
    }
}
