use super::place_path::PlacePath;
use crate::core::{BindingArena, BindingId};
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoanPlace {
    root: BindingId,
    path: PlacePath,
}

impl LoanPlace {
    pub fn of(expr: &TypedExpr) -> Option<Self> {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(Self::whole(*binding)),
            TypedExprKind::Struct(TypedStructExpr::Field(..)) => Self::of_field(expr),
            _ => None,
        }
    }

    pub fn may_be_read_by(expr: &TypedExpr) -> bool {
        matches!(
            expr.kind,
            TypedExprKind::Leaf(TypedLeaf::Local(_))
                | TypedExprKind::Struct(TypedStructExpr::Field(..))
        )
    }

    fn of_field(field: &TypedExpr) -> Option<Self> {
        let place = field.field_place()?;
        Some(Self {
            root: place.root,
            path: place.path.iter().map(|label| label.name.clone()).collect(),
        })
    }

    pub fn whole(root: BindingId) -> Self {
        Self {
            root,
            path: PlacePath::default(),
        }
    }

    pub fn root(&self) -> BindingId {
        self.root
    }

    pub fn path(&self) -> &PlacePath {
        &self.path
    }

    pub fn at(&self, path: PlacePath) -> Self {
        Self {
            root: self.root,
            path,
        }
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.root == other.root && self.path.overlaps(&other.path)
    }

    pub fn named(&self, bindings: &BindingArena) -> String {
        let mut written = String::from(bindings.get(self.root).name());
        for field in self.path.fields() {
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
