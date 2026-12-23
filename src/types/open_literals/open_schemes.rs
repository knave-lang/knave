use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::open_scheme::OpenScheme;
use crate::core::BindingId;

#[derive(Clone, Default)]
pub struct OpenSchemes {
    by_function: Rc<FxHashMap<BindingId, OpenScheme>>,
}

impl OpenSchemes {
    pub(in crate::types) fn of(&self, function: BindingId) -> Option<&OpenScheme> {
        self.by_function.get(&function)
    }

    pub(in crate::types) fn with(&self, function: BindingId, scheme: Option<&OpenScheme>) -> Self {
        let mut by_function = FxHashMap::clone(&self.by_function);
        by_function.remove(&function);
        by_function.extend(scheme.map(|scheme| (function, scheme.clone())));
        Self {
            by_function: Rc::new(by_function),
        }
    }
}

impl FromIterator<(BindingId, OpenScheme)> for OpenSchemes {
    fn from_iter<Schemes: IntoIterator<Item = (BindingId, OpenScheme)>>(schemes: Schemes) -> Self {
        Self {
            by_function: Rc::new(schemes.into_iter().collect()),
        }
    }
}
