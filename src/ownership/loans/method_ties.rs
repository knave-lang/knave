use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::signatures::{MethodElisions, TraitMethodElisions};
use crate::types::{
    DefinitionTable, ReceiverKind, TemplateTies, Type, TypeLifetimes, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram,
};

const RECEIVER: usize = 0;

pub struct MethodTies<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    elisions: TraitMethodElisions,
}

impl<'p> MethodTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
            elisions: TraitMethodElisions::new(program),
        }
    }

    pub fn of(&self, callee: &TypedExpr) -> Option<TemplateTies> {
        let method = self.trait_method(callee)?;
        let Type::Function(_, _, result) = &callee.ty else {
            return None;
        };
        let elides_its_lifetime =
            self.program.type_holds_borrow(result) && !TypeLifetimes::of(result).names_written();
        let lent = elides_its_lifetime.then(|| self.lent_by(method))?;
        Some(TemplateTies::new(
            &lent.into_iter().collect::<Vec<_>>(),
            &[],
        ))
    }

    fn trait_method(&self, callee: &TypedExpr) -> Option<BindingId> {
        let TypedExprKind::Leaf(TypedLeaf::Global(name)) = callee.kind else {
            return None;
        };
        let methods = self.program.declarations.traits().methods();
        methods.trait_defining(name).map(|_| name)
    }

    fn lent_by(&self, method: BindingId) -> FxHashSet<usize> {
        let methods = MethodElisions::new(self.program, &self.definitions, &self.elisions);
        let lifetimes = methods.lifetimes(method);
        match methods.receiver(method) {
            _ if lifetimes.shares_lifetime() => lifetimes.sharing_positions().clone(),
            Some(ReceiverKind::Shared | ReceiverKind::Mutable) => FxHashSet::from_iter([RECEIVER]),
            _ => FxHashSet::default(),
        }
    }
}
