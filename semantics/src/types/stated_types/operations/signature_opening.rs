use rustc_hash::FxHashMap;

use crate::types::stated_types::holes::TypeHoles;
use crate::types::ty::Type;

#[derive(Default)]
pub(super) struct SignatureOpening {
    earlier: FxHashMap<Type, Option<Type>>,
}

impl SignatureOpening {
    pub(super) fn open(mut self, signature: &Type, holes: &mut TypeHoles) -> Type {
        signature.map_parts(|part| {
            let opened = self.open_part(part, holes);
            self.remember(part, &opened);
            opened
        })
    }

    fn open_part(&self, ty: &Type, holes: &mut TypeHoles) -> Type {
        if let Some(Some(opened)) = self.earlier.get(ty) {
            return opened.clone();
        }
        if ty.parts().is_empty() {
            return holes.opened(ty);
        }
        ty.map_parts(|part| self.open_part(part, holes))
    }

    fn remember(&mut self, part: &Type, opened: &Type) {
        let remembered = (self.earlier.entry(part.clone())).or_insert_with(|| Some(opened.clone()));
        if remembered.as_ref() != Some(opened) {
            *remembered = None;
        }
        for (part, opened) in part.parts().into_iter().zip(opened.parts()) {
            self.remember(part, opened);
        }
    }
}
