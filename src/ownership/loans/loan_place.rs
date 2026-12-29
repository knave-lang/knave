use std::rc::Rc;

use crate::core::{BindingArena, BindingId};
use crate::types::{TypedBinder, TypedExpr, TypedExprKind, TypedStructExpr};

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

    pub fn field_names(&self) -> impl Iterator<Item = &str> + Clone {
        self.fields.iter().map(|field| &**field)
    }

    pub fn is_part_of(&self, local: &TypedBinder) -> bool {
        let is_reached_through_a_reference = local.ty.is_reference() && !self.fields.is_empty();
        self.root == local.binding && !is_reached_through_a_reference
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
    use crate::types::{TypedControl, TypedExprKind};

    struct ArmPlace;

    impl ArmPlace {
        fn is_part_of_its_binder(scrutinee: &str, body: &str) -> bool {
            let source = LambdaSource::new(&format!(
                "(defstruct car :make string)\n\n(defn main ()\n  (local owned (->car :make (str \"a\")))\n  (local m (match {scrutinee} (c {body})))\n  (prn m))",
            ));
            let TypedExprKind::Control(TypedControl::Match(matched)) = &source.bound("m").kind
            else {
                unreachable!("the value is a match")
            };
            let arm = &matched.arms[0];
            let binders = arm.pattern.binders();
            let argument = arm.body.tail().expect("a tail").children();
            let place = LoanPlace::of(argument.last().expect("an argument")).expect("a place");
            place.is_part_of(binders[0])
        }
    }

    #[test]
    fn a_field_of_an_owned_binder_is_part_of_it() {
        assert!(ArmPlace::is_part_of_its_binder("owned", "(len (:make c))"));
    }

    #[test]
    fn a_field_behind_a_reference_binder_is_not_part_of_it() {
        assert!(!ArmPlace::is_part_of_its_binder(
            "(ref owned)",
            "(len (:make c))"
        ));
    }

    #[test]
    fn a_reference_binder_is_part_of_itself() {
        assert!(ArmPlace::is_part_of_its_binder("(ref owned)", "(ref c)"));
    }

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
