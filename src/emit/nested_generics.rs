use crate::types::{Bound, GenericId, GenericParam, MentionedGenerics, Type, TypedProgram};

pub(super) struct NestedGenerics<'a> {
    program: &'a TypedProgram,
    declared: MentionedGenerics,
}

impl<'a> NestedGenerics<'a> {
    pub(super) fn of(program: &'a TypedProgram, signature: &Type) -> Vec<GenericParam> {
        let mut nested = Self {
            program,
            declared: MentionedGenerics::default(),
        };
        let (associated, declared): (Vec<GenericId>, Vec<GenericId>) =
            (MentionedGenerics::of(signature).into_ids().into_iter())
                .partition(|generic| nested.is_associated(*generic));
        for generic in declared {
            nested.declare(generic);
        }
        for generic in associated {
            nested.declare_implementor(generic);
        }
        nested.params().cloned().collect()
    }

    fn is_associated(&self, generic: GenericId) -> bool {
        self.program.generic_origins.is_associated_type(generic)
    }

    fn declare(&mut self, generic: GenericId) {
        let program = self.program;
        self.declared
            .reach(generic, &|reached| Self::bounds_of(program, reached));
    }

    fn bounds_of(program: &'a TypedProgram, generic: GenericId) -> impl Iterator<Item = &'a Bound> {
        let written = Self::declaration_of(program, generic).map(|param| &param.bounds);
        let implied = written.and_then(|_| program.implied_bounds.get(&generic));
        written.into_iter().chain(implied).flatten()
    }

    fn declaration_of(program: &'a TypedProgram, generic: GenericId) -> Option<&'a GenericParam> {
        (program.generics.get(&generic))
            .filter(|_| !program.generic_origins.is_associated_type(generic))
    }

    fn declare_implementor(&mut self, associated: GenericId) {
        if (self.params()).any(|param| Self::binds(param, associated)) {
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

    fn params(&self) -> impl Iterator<Item = &'a GenericParam> {
        let program = self.program;
        (self.declared.ids().iter())
            .filter_map(move |generic| Self::declaration_of(program, *generic))
    }
}
