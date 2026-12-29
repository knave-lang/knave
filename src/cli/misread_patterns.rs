use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::expand::{OpenNames, PatternName, ReachNode};
use crate::types::{Type, TypedExpr, TypedProgram};

pub struct MisreadPatterns<'p> {
    program: &'p TypedProgram,
    binder_types: FxHashMap<BindingId, &'p Type>,
}

impl<'p> MisreadPatterns<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        let modules = program.modules.iter();
        let definitions = modules.flat_map(|module| &module.definitions);
        let mut binder_types = FxHashMap::default();
        let mut pending: Vec<&TypedExpr> =
            definitions.map(|definition| &definition.value).collect();
        while let Some(expr) = pending.pop() {
            let binders = expr.binders().into_iter();
            binder_types.extend(binders.map(|binder| (binder.binding, &binder.ty)));
            pending.extend(expr.children());
        }
        Self {
            program,
            binder_types,
        }
    }

    pub fn users(&self, names: &OpenNames) -> FxHashSet<ReachNode> {
        let binders = names.patterns().iter();
        binders
            .filter(|pattern| self.may_name_a_case(pattern))
            .map(|pattern| pattern.user)
            .collect()
    }

    fn may_name_a_case(&self, pattern: &PatternName) -> bool {
        let binder = pattern.binder.as_ref();
        let ty = binder.and_then(|binder| self.binder_types.get(binder));
        ty.is_some_and(|ty| match ty.innermost_referent() {
            Type::Var(_) | Type::Generic(_) => true,
            Type::Named(owner, _) => self.has_case(*owner, &pattern.name),
            _ => false,
        })
    }

    fn has_case(&self, owner: BindingId, name: &str) -> bool {
        let enums = self.program.declarations.types().enums();
        enums.get(owner).is_some_and(|definition| {
            let mut cases = definition.variants.iter();
            cases.any(|case| *case.name == *name)
        })
    }
}
