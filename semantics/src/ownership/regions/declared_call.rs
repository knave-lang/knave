use super::iterator_callees::IteratorCallees;
use crate::types::{
    Bound, DefinitionTable, GenericId, GenericParam, MentionedGenerics, OpaqueTypes, PassedCall,
    SchemeBindings, TraitTable, Type, TypedDefinition, TypedExprKind, TypedLeaf, TypedProgram,
};

pub(super) struct DeclaredCall<'d> {
    definition: Option<&'d TypedDefinition>,
    instantiated: &'d Type,
    traits: &'d TraitTable,
    opaque_types: OpaqueTypes<'d>,
    takes_any_iterator: bool,
}

impl<'d> DeclaredCall<'d> {
    pub(super) fn of(
        definitions: &DefinitionTable<'d>,
        program: &'d TypedProgram,
        call: PassedCall<'d>,
    ) -> Self {
        let definition = match call.callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => definitions.definition(function),
            _ => None,
        };
        Self {
            definition,
            instantiated: &call.callee.ty,
            traits: program.declarations.traits().table(),
            opaque_types: OpaqueTypes::new(program.declarations.types().rust_types()),
            takes_any_iterator: IteratorCallees::of(program).include(call.callee),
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
        let may_share_a_generic = !self.has_its_own_type(parameter);
        self.may_need_more_than_an_iterator(parameter)
            || self.meets_its_type(parameter, position)
            || (may_share_a_generic && self.shares_a_generic(parameter, position))
    }

    pub(super) fn joins_results_of(&self, position: usize) -> bool {
        match self.parameters().get(position) {
            Some(Type::Function(_, inputs, result)) if self.definition.is_some() => {
                self.shares_a_generic(result, position)
                    || MentionedGenerics::of(result)
                        .into_ids()
                        .into_iter()
                        .any(|generic| inputs.iter().any(|input| input.mentions(generic)))
            }
            _ => true,
        }
    }

    fn may_need_more_than_an_iterator(&self, parameter: &Type) -> bool {
        self.definition.is_none()
            && !self.takes_any_iterator
            && self.opaque_types.occur_in(parameter)
    }

    fn meets_its_type(&self, parameter: &Type, position: usize) -> bool {
        self.others(position)
            .filter(|other| !self.are_separate(parameter, other))
            .any(|other| self.shares_a_part(parameter, other))
    }

    fn others(&self, position: usize) -> impl Iterator<Item = &'d Type> {
        (self.parameters().iter().enumerate())
            .filter(move |(other, _)| *other != position)
            .map(|(_, parameter)| parameter)
    }

    fn are_separate(&self, parameter: &Type, other: &Type) -> bool {
        self.definition.is_some()
            && self.has_its_own_type(parameter)
            && self.has_its_own_type(other)
    }

    fn shares_a_part(&self, part: &Type, other: &Type) -> bool {
        (self.has_its_own_type(part) && other.contains(part))
            || (part.parts().into_iter()).any(|inner| self.shares_a_part(inner, other))
    }

    fn has_its_own_type(&self, ty: &Type) -> bool {
        matches!(ty, Type::Function(..)) || self.opaque_types.is_opaque(ty)
    }

    fn shares_a_generic(&self, ty: &Type, position: usize) -> bool {
        MentionedGenerics::of(ty)
            .into_ids()
            .into_iter()
            .any(|generic| self.needs_a_lost_trait(generic) || self.is_beside(generic, position))
    }

    fn needs_a_lost_trait(&self, generic: GenericId) -> bool {
        let Some(definition) = self.definition else {
            return true;
        };
        let bound_to =
            SchemeBindings::new(&definition.scheme).of_parameter(self.instantiated, generic);
        (self.generics().iter())
            .filter(|param| param.id == generic)
            .flat_map(|param| &param.bounds)
            .any(|bound| !bound_to.as_ref().is_some_and(|ty| self.keeps(bound, ty)))
    }

    fn keeps(&self, bound: &Bound, ty: &Type) -> bool {
        let lost = |part: &Type, _: &Bound| self.has_its_own_type(part).then_some(false);
        self.traits.satisfies(bound, ty, &lost)
    }

    fn is_beside(&self, generic: GenericId, position: usize) -> bool {
        self.others(position)
            .any(|parameter| parameter.mentions(generic))
    }
}
