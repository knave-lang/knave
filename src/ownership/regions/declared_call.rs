use crate::types::{
    Bound, DefinitionTable, GenericId, GenericParam, MentionedGenerics, OpaqueTypes, PassedCall,
    SchemeBindings, TraitTable, Type, TypedDefinition, TypedExprKind, TypedLeaf, TypedProgram,
};

pub(super) struct DeclaredCall<'d> {
    definition: Option<&'d TypedDefinition>,
    instantiated: &'d Type,
    traits: &'d TraitTable,
    opaque_types: OpaqueTypes<'d>,
}

impl<'d> DeclaredCall<'d> {
    pub(super) fn of(
        definitions: &DefinitionTable<'d>,
        program: &'d TypedProgram,
        call: PassedCall<'d>,
    ) -> Self {
        let definition = match call.callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => definitions.definition(function),
            _ => None,
        };
        Self {
            definition,
            instantiated: &call.callee.ty,
            traits: program.declarations.traits().table(),
            opaque_types: OpaqueTypes::new(program.declarations.types().rust_types()),
        }
    }

    fn parameters(&self) -> &'d [Type] {
        let declared = (self.definition).map_or(self.instantiated, |found| &found.scheme.body);
        declared.parameters().unwrap_or_default()
    }

    fn generics(&self) -> &'d [GenericParam] {
        (self.definition).map_or(&[], |found| &found.scheme.params)
    }

    pub(super) fn joins_another_value(&self, position: usize) -> bool {
        let Some(parameter) = self.parameters().get(position) else {
            return true;
        };
        match parameter {
            Type::Function(..) => false,
            _ if self.definition.is_none() => self.repeats_type(parameter),
            _ if self.opaque_types.is_opaque(parameter) => false,
            _ => self.shares_a_generic(parameter, position),
        }
    }

    pub(super) fn joins_results_of(&self, position: usize) -> bool {
        match self.parameters().get(position) {
            Some(Type::Function(_, inputs, result)) => {
                self.shares_a_generic(result, position)
                    || MentionedGenerics::of(result)
                        .into_iter()
                        .any(|generic| inputs.iter().any(|input| input.mentions(generic)))
            }
            _ => false,
        }
    }

    fn repeats_type(&self, parameter: &Type) -> bool {
        self.parameters()
            .iter()
            .filter(|other| *other == parameter)
            .count()
            > 1
    }

    fn shares_a_generic(&self, ty: &Type, position: usize) -> bool {
        MentionedGenerics::of(ty)
            .into_iter()
            .any(|generic| self.needs_a_lost_trait(generic) || self.is_beside(generic, position))
    }

    fn needs_a_lost_trait(&self, generic: GenericId) -> bool {
        let Some(definition) = self.definition else {
            return false;
        };
        let bound_to = SchemeBindings::new(definition).of_parameter(self.instantiated, generic);
        (self.generics().iter())
            .filter(|param| param.id == generic)
            .flat_map(|param| &param.bounds)
            .any(|bound| !bound_to.as_ref().is_some_and(|ty| self.keeps(bound, ty)))
    }

    fn keeps(&self, bound: &Bound, ty: &Type) -> bool {
        let lost = |part: &Type, _: &Bound| {
            let has_its_own_type =
                matches!(part, Type::Function(..)) || self.opaque_types.is_opaque(part);
            has_its_own_type.then_some(false)
        };
        self.traits.satisfies(bound, ty, &lost)
    }

    fn is_beside(&self, generic: GenericId, position: usize) -> bool {
        self.parameters()
            .iter()
            .enumerate()
            .any(|(other, parameter)| other != position && parameter.mentions(generic))
    }
}
