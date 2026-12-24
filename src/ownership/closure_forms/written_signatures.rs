use crate::core::{BindingId, FieldLabel};
use crate::types::{
    DefinitionTable, Lifetime, Type, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr,
};

pub(super) struct WrittenSignatures<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
}

impl<'p> WrittenSignatures<'p> {
    pub(super) fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
        }
    }

    pub(super) fn of(&self, callee: &TypedExpr) -> Option<&'p Type> {
        match &callee.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.of_field(&owner.ty, label)
            }
            TypedExprKind::Call(maker, _) => self.of_made_function(maker),
            _ => self.of_definition(callee),
        }
    }

    pub(super) fn name_a_lifetime_no_call_chooses(&self, callee: &TypedExpr) -> bool {
        match &callee.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => (self
                .of_field(&owner.ty, label))
            .is_some_and(|field| !Self::written_in(field).is_empty()),
            TypedExprKind::Call(maker, _) => {
                (self.of_definition(maker)).is_some_and(Self::names_a_lifetime_once)
            }
            _ => self.is_a_value_that_writes_a_lifetime(callee),
        }
    }

    pub(super) fn of_definition(&self, callee: &TypedExpr) -> Option<&'p Type> {
        self.definitions
            .called_definition(callee)
            .map(|definition| &definition.scheme.body)
    }

    fn is_a_value_that_writes_a_lifetime(&self, callee: &TypedExpr) -> bool {
        !self.program.template_borrows.is_template(callee)
            && (self.definitions.called_definition(callee)).is_some_and(|definition| {
                definition.value.lambda_value().is_none() && !definition.scheme.lifetimes.is_empty()
            })
    }

    fn names_a_lifetime_once(made: &Type) -> bool {
        let written = Self::written_in(made);
        (written.iter())
            .any(|lifetime| written.iter().filter(|other| *other == lifetime).count() == 1)
    }

    fn written_in(ty: &Type) -> Vec<BindingId> {
        let own = match ty {
            Type::Ref(Lifetime::Written(written), _) | Type::Mut(Lifetime::Written(written), _) => {
                Some(*written)
            }
            _ => None,
        };
        let in_parts = ty.parts().into_iter().flat_map(Self::written_in);
        own.into_iter().chain(in_parts).collect()
    }

    fn of_field(&self, owner: &Type, label: &FieldLabel) -> Option<&'p Type> {
        let structs = self.program.declarations.types().structs();
        structs.behind(owner)?.definition.field(&label.name)
    }

    fn of_made_function(&self, maker: &TypedExpr) -> Option<&'p Type> {
        match self.of_definition(maker)? {
            Type::Function(_, _, made) => Some(made),
            _ => None,
        }
    }
}
