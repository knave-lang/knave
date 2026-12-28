use crate::emit::types::lifetimes::TypePlace;
use crate::types::Type;

pub(in crate::emit) trait TypeSpelling {
    fn show_at(&self, shown: &Type, place: &TypePlace) -> String;
}
