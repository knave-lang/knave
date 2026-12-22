use crate::types::{Bound, GenericId, GenericParam, MentionedGenerics, Type, TypedProgram};

pub(super) struct NestedGenerics<'a> {
    program: &'a TypedProgram,
    params: Vec<GenericParam>,
}

impl<'a> NestedGenerics<'a> {
    pub(super) fn of(program: &'a TypedProgram, signature: &Type) -> Vec<GenericParam> {
        let mut nested = Self {
            program,
            params: Vec::new(),
        };
        let (associated, declared): (Vec<GenericId>, Vec<GenericId>) =
            (MentionedGenerics::of(signature).into_iter())
                .partition(|generic| nested.is_associated(*generic));
        for generic in declared {
            nested.declare(generic);
        }
        for generic in associated {
            nested.declare_implementor(generic);
        }
        nested.params
    }

    fn is_associated(&self, generic: GenericId) -> bool {
        self.program.associated_generics.contains_key(&generic)
    }

    fn declare(&mut self, generic: GenericId) {
        if self.is_associated(generic) || self.params.iter().any(|param| param.id == generic) {
            return;
        }
        let Some(param) = self.program.generics.get(&generic) else {
            return;
        };
        self.params.push(param.clone());
        for mentioned in self.mentioned_by_bounds(param) {
            self.declare(mentioned);
        }
    }

    fn mentioned_by_bounds(&self, param: &GenericParam) -> Vec<GenericId> {
        let implied = self.program.implied_bounds.get(&param.id);
        (param.bounds.iter())
            .chain(implied.into_iter().flatten())
            .filter_map(|bound| bound.argument.as_ref())
            .flat_map(MentionedGenerics::of)
            .collect()
    }

    fn declare_implementor(&mut self, associated: GenericId) {
        if self
            .params
            .iter()
            .any(|param| Self::binds(param, associated))
        {
            return;
        }
        let implementor = (self.program.generics.values())
            .filter(|param| Self::binds(param, associated))
            .map(|param| param.id)
            .min();
        if let Some(implementor) = implementor {
            self.declare(implementor);
        }
    }

    fn binds(param: &GenericParam, associated: GenericId) -> bool {
        let is_associated = |bound: &Bound| bound.argument == Some(Type::Generic(associated));
        param.bounds.iter().any(is_associated)
    }
}
