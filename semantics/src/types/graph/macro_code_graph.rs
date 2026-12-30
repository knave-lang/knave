use super::DefinitionGraph;
use super::check_scope::CheckScope;
use crate::core::{BindingId, BindingKind};
use crate::expand::Program;

pub struct MacroCodeGraph;

impl MacroCodeGraph {
    pub fn of(program: &Program) -> DefinitionGraph<'_> {
        let scope = CheckScope::of_macro_code(program, Self::macro_code_in(program));
        DefinitionGraph::within(program, scope)
    }

    fn macro_code_in(program: &Program) -> Vec<BindingId> {
        let whole = DefinitionGraph::within(program, CheckScope::whole(program));
        let is_macro_code = |binding: &BindingId| {
            matches!(program.bindings.get(*binding).kind(), BindingKind::Macro(_))
                || whole.dependencies().is_compile_time_only(*binding)
        };
        whole.order().filter(is_macro_code).collect()
    }
}
