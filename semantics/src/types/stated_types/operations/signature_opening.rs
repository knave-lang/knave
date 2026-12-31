use crate::types::stated_types::holes::TypeHoles;
use crate::types::ty::Type;

#[derive(Default)]
pub(super) struct SignatureOpening<'t> {
    earlier: Vec<OpenedPart<'t>>,
}

struct OpenedPart<'t> {
    known: &'t Type,
    opened: Option<Type>,
}

impl<'t> SignatureOpening<'t> {
    pub(super) fn open(mut self, signature: &'t Type, holes: &mut TypeHoles) -> Type {
        let mut parts = Vec::new();
        for part in signature.parts() {
            let opened = self.open_part(part, holes);
            self.remember(part, &opened);
            parts.push(opened);
        }
        let mut parts = parts.into_iter();
        signature.map_parts(|part| parts.next().unwrap_or_else(|| part.clone()))
    }

    fn open_part(&self, ty: &Type, holes: &mut TypeHoles) -> Type {
        if let Some(opened) = self.opened_earlier(ty) {
            return opened.clone();
        }
        if ty.parts().is_empty() {
            return holes.opened(ty);
        }
        ty.map_parts(|part| self.open_part(part, holes))
    }

    fn opened_earlier(&self, ty: &Type) -> Option<&Type> {
        let earlier = self.earlier.iter().find(|earlier| earlier.known == ty)?;
        earlier.opened.as_ref()
    }

    fn remember(&mut self, part: &'t Type, opened: &Type) {
        match (self.earlier.iter_mut()).find(|earlier| earlier.known == part) {
            Some(earlier) if earlier.opened.as_ref() != Some(opened) => earlier.opened = None,
            Some(_) => {}
            None => self.earlier.push(OpenedPart {
                known: part,
                opened: Some(opened.clone()),
            }),
        }
        for (part, opened) in part.parts().into_iter().zip(opened.parts()) {
            self.remember(part, opened);
        }
    }
}
