use std::rc::Rc;

use crate::core::{BindingArena, BindingId};
use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootTie {
    Outlives,
    Lent,
    Captured,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoanPlace {
    root: BindingId,
    fields: Vec<Rc<str>>,
    tie: RootTie,
}

impl LoanPlace {
    pub fn of(expr: &TypedExpr) -> Option<Self> {
        let place = expr.field_place()?;
        Some(Self {
            root: place.root,
            fields: place.path.iter().map(|label| label.name.clone()).collect(),
            tie: if Self::reads_through_a_reference(expr) {
                RootTie::Outlives
            } else {
                RootTie::Lent
            },
        })
    }

    fn reads_through_a_reference(place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                owner.ty.is_reference() || Self::reads_through_a_reference(owner)
            }
            _ => false,
        }
    }

    pub fn tied(self, tie: RootTie) -> Self {
        match self.tie {
            RootTie::Outlives => self,
            RootTie::Lent | RootTie::Captured => Self { tie, ..self },
        }
    }

    pub fn tie(&self) -> RootTie {
        self.tie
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
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::loan_names::LoanNames;
    use crate::source::SourceMap;

    #[test]
    fn a_field_read_is_a_place_written_from_its_root_and_a_call_is_not() {
        let source = LambdaSource::new(
            "(defstruct car :make string :year i64)\n\n(defn main ()\n  (local c (->car :make (str \"a\") :year 1))\n  (local m (:make c))\n  (local n (len (:make c)))\n  (println m n))",
        );
        let field = source.bound("m");
        let place = LoanPlace::of(field).expect("a field read is a place");
        let sources = SourceMap::default();
        let names = LoanNames::new(&source.program().bindings, &sources);
        assert_eq!(place.named(names.bindings()), "c.make");
        assert_eq!(LoanPlace::of(source.bound("n")), None);
    }
}
