use super::held_functions::HeldFunctions;
use super::shared_annotations::SharedAnnotations;
use super::shared_let::SharedLet;
use crate::types::Type;

pub(super) struct LetEntries<'a> {
    ty: &'a Type,
    held: HeldFunctions,
    entered: HeldFunctions,
    is_known: bool,
}

impl<'a> LetEntries<'a> {
    pub(super) fn beginning(ty: &'a Type, held: HeldFunctions) -> Self {
        Self {
            ty,
            held,
            entered: HeldFunctions::default(),
            is_known: true,
        }
    }

    pub(super) fn enter(&mut self, entered: Option<HeldFunctions>) {
        match entered {
            Some(entered) => {
                self.held.extend(entered.clone());
                self.entered.extend(entered);
            }
            None => self.is_known = false,
        }
    }

    pub(super) fn shared_let(&self, annotations: &SharedAnnotations<'_>) -> Option<SharedLet> {
        let places =
            (self.is_known).then(|| self.held.places().shared_with(self.entered.places()))?;
        (!places.is_empty()).then(|| SharedLet::new(annotations.annotation_of(self.ty), places))
    }
}
