use crate::core::PrimitiveType;
use crate::types::ty::Type;

pub struct LentText<'t>(&'t Type);

impl<'t> LentText<'t> {
    pub fn new(lent: &'t Type) -> Self {
        Self(lent)
    }

    pub fn has_a_view(&self) -> bool {
        match self.0 {
            Type::Named(_, arguments) => {
                matches!(arguments.as_slice(), [one] if Self(one).is_viewed_as_a_part())
            }
            _ => self.is_owned() || self.is_generic(),
        }
    }

    pub fn is_owned(&self) -> bool {
        matches!(self.0, Type::Ref(_, text) if **text == Type::Primitive(PrimitiveType::String))
    }

    fn is_viewed_as_a_part(&self) -> bool {
        self.is_owned() || self.is_generic() || self.is_a_view()
    }

    fn is_generic(&self) -> bool {
        matches!(self.0, Type::Ref(_, text) if matches!(**text, Type::Generic(_)))
    }

    fn is_a_view(&self) -> bool {
        matches!(self.0, Type::Ref(_, view) if view.without_written_lifetimes() == Type::str_ref())
    }
}
