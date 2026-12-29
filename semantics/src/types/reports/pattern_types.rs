use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::declarations::Declarations;
use crate::types::generic_registry::GenericOrigins;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedProgram};

pub struct PatternTypes {
    pub(in crate::types) binders: FxHashMap<BindingId, Type>,
    pub(in crate::types) declarations: Declarations,
    pub(in crate::types) generics: GenericOrigins,
}

impl PatternTypes {
    pub fn of(program: TypedProgram) -> Self {
        let mut binders = FxHashMap::default();
        let definitions = (program.modules.iter()).flat_map(|module| &module.definitions);
        let mut pending: Vec<&TypedExpr> =
            definitions.map(|definition| &definition.value).collect();
        while let Some(expr) = pending.pop() {
            let bound = expr.binders().into_iter();
            binders.extend(bound.map(|binder| (binder.binding, binder.ty.clone())));
            pending.extend(expr.children());
        }
        Self {
            binders,
            declarations: program.declarations,
            generics: program.generic_origins,
        }
    }

    pub fn may_be_a_case(&self, binder: BindingId, name: &str) -> bool {
        let ty = self.binders.get(&binder).map(Type::innermost_referent);
        ty.is_some_and(|ty| match ty {
            Type::Var(_) => true,
            Type::Generic(generic) => !self.generics.is_literal(*generic),
            Type::Named(owner, _) => self.has_case(*owner, name),
            _ => false,
        })
    }

    fn has_case(&self, owner: BindingId, name: &str) -> bool {
        let enums = self.declarations.types().enums();
        enums.get(owner).is_some_and(|definition| {
            let mut cases = definition.variants.iter();
            cases.any(|case| *case.name == *name)
        })
    }
}
