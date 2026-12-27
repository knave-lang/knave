use std::rc::Rc;

use crate::core::{BindingArena, BindingId};
use crate::types::typed::{TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoanPlace {
    root: BindingId,
    fields: Vec<Rc<str>>,
}

impl LoanPlace {
    pub fn of(expr: &TypedExpr) -> Option<Self> {
        let place = expr.field_place()?;
        Some(Self {
            root: place.root,
            fields: place.path.iter().map(|label| label.name.clone()).collect(),
        })
    }

    pub fn read_by(expr: &TypedExpr) -> Option<Self> {
        match &expr.kind {
            TypedExprKind::Deref(place) => Self::of(place),
            _ => Self::of(expr),
        }
    }

    pub fn owner_at_the_root(owner: &TypedExpr) -> &TypedExpr {
        match &owner.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(inner, _)) => {
                Self::owner_at_the_root(inner)
            }
            _ => owner,
        }
    }

    pub fn root(&self) -> BindingId {
        self.root
    }

    pub(super) fn is_whole(&self) -> bool {
        self.fields.is_empty()
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.root == other.root
            && self
                .fields
                .iter()
                .zip(&other.fields)
                .all(|(field, other_field)| field == other_field)
    }

    pub fn named(&self, bindings: &BindingArena) -> String {
        let mut written = String::from(bindings.get(self.root).name());
        for field in &self.fields {
            written.push('.');
            written.push_str(field);
        }
        written
    }
}

#[cfg(test)]
mod tests {
    use super::LoanPlace;
    use crate::types::TypedProgramFixture;

    #[test]
    fn a_field_read_is_a_place_written_from_its_root_and_a_call_is_not() {
        let fixture = TypedProgramFixture::new(
            "(defstruct car :make string :year i64)\n\n(defn made ()\n  (local c (->car :make (str \"a\") :year 1))\n  (local m (:make c))\n  (println m))\n\n(defn sized ()\n  (local c (->car :make (str \"a\") :year 1))\n  (local n (len (:make c)))\n  (println n))\n\n(defn main () (made) (sized))",
        );
        let place = LoanPlace::of(fixture.last_let_value("made")).expect("a field read is a place");
        assert_eq!(place.named(&fixture.program().bindings), "c.make");
        assert_eq!(LoanPlace::of(fixture.last_let_value("sized")), None);
    }
}
