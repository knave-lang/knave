use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::{
    DefinitionTable, Lifetime, PassedCall, Type, TypeLifetimes, TypedControl, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct CoercedReads<'p> {
    definitions: DefinitionTable<'p>,
    locals: FxHashMap<BindingId, &'p Type>,
}

impl<'p> CoercedReads<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        let mut locals = FxHashMap::default();
        for definition in program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
        {
            Self::collect_locals(&definition.value, &mut locals);
        }
        Self {
            definitions: DefinitionTable::of(program),
            locals,
        }
    }

    fn collect_locals(expr: &'p TypedExpr, locals: &mut FxHashMap<BindingId, &'p Type>) {
        let mut pending = vec![expr];
        while let Some(expr) = pending.pop() {
            let binders = expr.binders().into_iter();
            locals.extend(binders.map(|binder| (binder.binding, &binder.ty)));
            pending.extend(expr.children());
        }
    }

    pub fn layers_coerced_away(&self, read: &TypedExpr) -> usize {
        self.type_before_coercion(read).map_or(0, |before| {
            Self::depth(before).saturating_sub(Self::depth(&read.ty))
        })
    }

    fn type_before_coercion<'e>(&'e self, read: &'e TypedExpr) -> Option<&'e Type> {
        match &read.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.locals.get(binding).copied(),
            TypedExprKind::Deref(reference) => Some(reference.ty.referent()),
            TypedExprKind::Control(TypedControl::Block(block)) => block.tail().map(|tail| &tail.ty),
            _ => self.result_type(PassedCall::of(read)?.callee),
        }
    }

    fn result_type<'e>(&self, callee: &'e TypedExpr) -> Option<&'e Type> {
        let definition = self.definitions.called_definition(callee);
        if let Some(Type::Function(_, _, declared)) = definition.map(|found| &found.value.ty)
            && !Self::gives_each_reference_its_own_lifetime(declared)
        {
            return None;
        }
        match &callee.ty {
            Type::Function(_, _, result) => Some(result.as_ref()),
            _ => None,
        }
    }

    fn gives_each_reference_its_own_lifetime(declared: &Type) -> bool {
        let lifetimes = TypeLifetimes::of(declared).all();
        let distinct: FxHashSet<Lifetime> = lifetimes.iter().copied().collect();
        distinct.len() == lifetimes.len()
    }

    fn depth(ty: &Type) -> usize {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => 1 + Self::depth(inner),
            _ => 0,
        }
    }
}
