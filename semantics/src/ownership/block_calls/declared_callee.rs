use super::trait_method_callee::TraitMethodCallee;
use crate::core::BindingId;
use crate::types::{Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct DeclaredCallee<'c, 'p> {
    program: &'p TypedProgram,
    callee: &'c TypedExpr,
    definition: Option<&'p TypedDefinition>,
}

impl<'c, 'p> DeclaredCallee<'c, 'p> {
    pub fn new(
        program: &'p TypedProgram,
        callee: &'c TypedExpr,
        definition: Option<&'p TypedDefinition>,
    ) -> Self {
        Self {
            program,
            callee,
            definition,
        }
    }

    pub fn lends_a_written_mut_at_the_call(&self, position: usize) -> bool {
        if let Some(method) = TraitMethodCallee::method(self.program, self.callee) {
            return self.is_receiver(method, position);
        }
        !self.program.templates.borrows.is_template(self.callee) || self.takes_a_mut(position)
    }

    fn is_receiver(&self, method: BindingId, position: usize) -> bool {
        let methods = self.program.declarations.traits().methods();
        let has_a_receiver = (methods.get(&method)).is_some_and(|info| info.receiver.is_some());
        position == 0 && has_a_receiver
    }

    fn takes_a_mut(&self, position: usize) -> bool {
        let declared = self.types();
        if declared.is_empty() {
            Self::is_mut_at(&self.callee.ty, position)
        } else {
            (declared.into_iter()).all(|ty| Self::is_mut_at(ty, position))
        }
    }

    fn is_mut_at(function: &Type, position: usize) -> bool {
        let parameter = (function.parameters()).and_then(|parameters| parameters.get(position));
        matches!(parameter, Some(Type::Mut(..)))
    }

    pub fn types(&self) -> Vec<&'p Type> {
        match &self.callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                let templates = self.program.templates.borrows.inline();
                let signatures = templates.signatures(template).iter();
                signatures.map(|scheme| &scheme.body).collect()
            }
            _ => (self.definition.map(|definition| &definition.scheme.body))
                .into_iter()
                .collect(),
        }
    }
}
