use crate::core::BindingId;
use crate::emit::fragment::{Code, Fragment};
use crate::emit::locals::LocalNames;
use crate::emit::pattern_emission::Prologue;
use crate::ownership::{DefinitionLocals, ParameterRebinder};
use crate::types::TypedLambda;

pub(super) struct ReboundParameters {
    bindings: Vec<BindingId>,
}

impl ReboundParameters {
    pub(super) fn of(closure: &TypedLambda, locals: &mut DefinitionLocals) -> Self {
        Self {
            bindings: ParameterRebinder::within(locals).rebind_changed_borrows_of(closure),
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub(super) fn ahead_of(&self, body: Vec<Fragment>, names: &LocalNames) -> Code {
        let prologue = self.prologue(names);
        Code::block(Fragment::braced(Prologue::ahead_of(body, &prologue)))
    }

    pub(super) fn prologue(&self, names: &LocalNames) -> Vec<Prologue> {
        (self.bindings.iter())
            .filter_map(|binding| names.get(*binding))
            .map(|name| Prologue::Assign {
                statement: format!("let mut {name} = {name};"),
            })
            .collect()
    }
}
