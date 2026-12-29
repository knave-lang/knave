use super::held_functions::HeldFunctions;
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

    pub(super) fn shared_type(&self) -> Option<&'a Type> {
        (self.is_known && self.held.share_a_place_with(&self.written)).then_some(self.ty)
    }
}
