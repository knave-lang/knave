use std::cell::OnceCell;
use std::rc::Rc;

use super::unreached_bodies::UnreachedBodies;
use super::unreached_functions::UnreachedFunctions;
use super::unreached_search::UnreachedSearch;
use crate::types::graph::DefinitionGraph;
use crate::types::typed::TypedProgram;

#[derive(Clone, Default)]
pub struct KnownUnreached {
    functions: Rc<OnceCell<Rc<UnreachedFunctions>>>,
}

impl KnownUnreached {
    pub(in crate::types) fn no_function() -> Self {
        Self {
            functions: Rc::new(OnceCell::from(Rc::default())),
        }
    }

    pub(in crate::types) fn functions(&self) -> Rc<UnreachedFunctions> {
        self.functions.get().cloned().unwrap_or_default()
    }

    pub fn bodies_in(&self, graph: &DefinitionGraph) -> UnreachedBodies {
        UnreachedBodies::among(graph, &self.functions())
    }

    pub(in crate::types) fn record_in(&self, typed: &mut TypedProgram, graph: &DefinitionGraph) {
        let known = self
            .functions
            .get_or_init(|| Rc::new(UnreachedSearch::new(typed, graph).found()));
        typed.ownership.reach.unreached = Rc::clone(known);
    }
}
