use super::held_functions::HeldFunctions;
use super::shared_let::SharedLet;
use super::shared_type::SharedType;
use crate::types::Type;

pub(super) struct LetEntries<'a> {
    ty: &'a Type,
    held: HeldFunctions,
    written: HeldFunctions,
    is_known: bool,
}

impl<'a> LetEntries<'a> {
    pub(super) fn beginning(ty: &'a Type, held: HeldFunctions) -> Self {
        Self {
            ty,
            held,
            written: HeldFunctions::default(),
            is_known: true,
        }
    }

    pub(super) fn write(&mut self, written: Option<HeldFunctions>) {
        match written {
            Some(written) => {
                self.held.extend(written.clone());
                self.written.extend(written);
            }
            None => self.is_known = false,
        }
    }

    pub(super) fn shared_let(&self, written: &SharedType<'_>) -> Option<SharedLet> {
        let places = (self.is_known).then(|| self.held.places_shared_with(&self.written))?;
        (!places.is_empty()).then(|| SharedLet::new(written.written(self.ty), places))
    }
}
