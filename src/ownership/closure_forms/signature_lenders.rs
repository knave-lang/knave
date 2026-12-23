use std::rc::Rc;

use crate::core::BindingId;
use crate::ownership::signatures::{MethodElisions, MethodLifetimes, TraitMethodElisions};
use crate::types::{
    DefinitionTable, Lifetime, Type, TypeLifetimes, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram,
};

const RECEIVER: usize = 0;

pub(super) struct SignatureLenders<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    elisions: TraitMethodElisions,
}

impl<'p> SignatureLenders<'p> {
    pub(super) fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
            elisions: TraitMethodElisions::new(program),
        }
    }

    pub(super) fn of(&self, callee: &TypedExpr, signature: (&[Type], &Type)) -> Vec<usize> {
        self.trait_method(callee)
            .and_then(|method| self.of_method(method, signature.0.len()))
            .unwrap_or_else(|| self.of_function_type(signature))
    }

    pub(super) fn method_lifetimes(&self, callee: &TypedExpr) -> Option<Rc<MethodLifetimes>> {
        self.trait_method(callee)
            .map(|method| self.methods().lifetimes(method))
    }

    fn of_method(&self, method: BindingId, parameters: usize) -> Option<Vec<usize>> {
        let lifetimes = self.methods().lifetimes(method);
        if lifetimes.shares_lifetime() {
            let sharing =
                (0..parameters).filter(|position| lifetimes.takes_shared_lifetime(*position));
            return Some(sharing.collect());
        }
        (self.methods().receiver(method)).map(|_| vec![RECEIVER])
    }

    fn of_function_type(&self, (parameters, result): (&[Type], &Type)) -> Vec<usize> {
        let returned = self.lifetimes_of(result);
        (parameters.iter().enumerate())
            .filter(|(_, parameter)| {
                (self.lifetimes_of(parameter).iter()).any(|lifetime| returned.contains(lifetime))
            })
            .map(|(position, _)| position)
            .collect()
    }

    fn lifetimes_of(&self, ty: &Type) -> Vec<Lifetime> {
        let named = TypeLifetimes::of(ty).all();
        if named.is_empty() && self.program.type_holds_borrow(ty) {
            vec![Lifetime::Elided]
        } else {
            named
        }
    }

    fn trait_method(&self, callee: &TypedExpr) -> Option<BindingId> {
        let TypedExprKind::Leaf(TypedLeaf::Global(name)) = callee.kind else {
            return None;
        };
        let methods = self.program.declarations.traits().methods();
        methods.trait_defining(name).map(|_| name)
    }

    fn methods(&self) -> MethodElisions<'_, 'p> {
        MethodElisions::new(self.program, self.definitions, &self.elisions)
    }
}
