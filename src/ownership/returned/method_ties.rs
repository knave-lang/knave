use crate::core::BindingId;
use crate::types::{DefinitionTable, TemplateTies, TypedExpr, TypedProgram};

const RECEIVER: usize = 0;

pub struct MethodTies<'p> {
    program: &'p TypedProgram,
}

impl<'p> MethodTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn of(&self, callee: &TypedExpr) -> Option<TemplateTies> {
        let lent = self.lent_positions(DefinitionTable::called_global(callee)?)?;
        Some(TemplateTies::new(&lent, &[]))
    }

    fn lent_positions(&self, method: BindingId) -> Option<Vec<usize>> {
        let methods = self.program.declarations.traits().methods();
        methods.get(&method)?.receiver?;
        let lifetimes = self.program.ownership.method_lifetimes.of(method);
        if lifetimes.shares_lifetime() {
            return Some(lifetimes.sharing_positions().iter().copied().collect());
        }
        Some(vec![RECEIVER])
    }
}
