use rustc_hash::FxHashMap;

use crate::types::ty::{GenericId, Type};

#[derive(Clone)]
pub(super) struct StartingType {
    body: Type,
    parts: Vec<Option<Type>>,
}

impl StartingType {
    pub(super) fn new(
        body: &Type,
        known: &FxHashMap<GenericId, Type>,
        is_inferred: impl Fn(&Type) -> bool,
    ) -> Self {
        let parts = (body.parts().into_iter())
            .map(|part| (!is_inferred(part)).then(|| part.substitute(known)));
        Self {
            parts: parts.collect(),
            body: body.clone(),
        }
    }

    pub(super) fn opened(&self, mut fresh: impl FnMut() -> Type) -> Type {
        let mut parts = (self.parts.iter())
            .map(|part| part.clone().unwrap_or_else(&mut fresh))
            .collect::<Vec<Type>>();
        match (&self.body, parts.pop()) {
            (Type::Function(kind, ..), Some(result)) => {
                Type::Function(*kind, parts, Box::new(result))
            }
            (body, _) => body.clone(),
        }
    }

    pub(super) fn is_pinned(&self) -> bool {
        self.parts.iter().flatten().all(Type::is_concrete)
    }
}
