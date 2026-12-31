use super::check_scope::CheckScope;
use crate::core::BindingId;
use crate::expand::Program;
use crate::types::program::graph::DefinitionGraph;

pub struct MacroCodeGraph;

impl MacroCodeGraph {
    pub fn of(program: &Program) -> DefinitionGraph<'_> {
        let scope = CheckScope::of_macro_code(program, Self::macro_code_in(program));
        DefinitionGraph::within(program, scope)
    }

    fn macro_code_in(program: &Program) -> Vec<BindingId> {
        let whole = DefinitionGraph::within(program, CheckScope::whole(program));
        (whole.order())
            .filter(|binding| whole.dependencies().is_compile_time_only(*binding))
            .collect()
    }
}
