use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::{StoringConstructor, TypedExprKind, TypedProgram};

pub struct ConstructorFields {
    by_constructor: FxHashMap<BindingId, Vec<Option<Rc<str>>>>,
}

impl ConstructorFields {
    pub fn of(program: &TypedProgram) -> Self {
        let by_constructor = program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| {
                let TypedExprKind::Fn(lambda) = &definition.value.kind else {
                    return None;
                };
                let constructor = StoringConstructor::building(lambda)?;
                let names = lambda
                    .params
                    .iter()
                    .map(|param| constructor.field_storing(param.binding))
                    .map(|label| label.map(|label| Rc::clone(&label.name)))
                    .collect();
                Some((definition.binding, names))
            })
            .collect();
        Self { by_constructor }
    }

    pub fn get(&self, constructor: &BindingId) -> Option<&Vec<Option<Rc<str>>>> {
        self.by_constructor.get(constructor)
    }
}
