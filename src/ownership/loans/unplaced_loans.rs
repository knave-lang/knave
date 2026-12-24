use super::certainty::Certainty;
use super::declared_parts::DeclaredParts;
use super::item_source::ItemSource;
use super::layer_marks::LayerMarks;
use crate::core::BindingId;
use crate::types::{Type, TypedProgram};

pub struct UnplacedLoans<'p> {
    program: &'p TypedProgram,
}

impl<'p> UnplacedLoans<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn reach_a_part_of(&self, owner: &Type) -> LayerMarks {
        match owner {
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.reach_a_part_of(inner),
            Type::Named(named, arguments) if self.holds_loans_apart(*named, arguments) => {
                LayerMarks::from(Certainty::InOneOfSeveralParts) & ItemSource::SingleValue.into()
            }
            _ => LayerMarks::NONE,
        }
    }

    fn holds_loans_apart(&self, owner: BindingId, arguments: &[Type]) -> bool {
        let borrowing_arguments = arguments
            .iter()
            .filter(|argument| self.program.type_holds_borrow(argument))
            .count();
        let parts = DeclaredParts::new(self.program);
        let written_lifetimes = parts.lifetimes(owner).written.len();
        match written_lifetimes + borrowing_arguments {
            0 => false,
            1 => written_lifetimes == 0 && parts.hides_a_lifetime(owner),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::UnplacedLoans;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::certainty::Certainty;
    use crate::types::Type;

    struct OwnerFixture;

    impl OwnerFixture {
        const DECLARATIONS: &str = "
            (defstruct labels :x (ref str) :y (ref str))
            (struct (apart 'a 'b) (x (ref 'a str)) (y (ref 'b str)))
            (struct (labeled t) (label (ref str)) (value t))";

        fn reached(owner: &str) -> Certainty {
            let source = LambdaSource::new(&format!(
                "{}\n(defn main () (local owner {owner}) (println 1))",
                Self::DECLARATIONS
            ));
            let owner: &Type = &source.bound("owner").ty;
            UnplacedLoans::new(source.program())
                .reach_a_part_of(owner)
                .certainty
        }
    }

    #[test]
    fn a_part_possibly_holds_a_loan_that_another_part_may_hold() {
        for owner in [
            r#"(pair "a" "b")"#,
            r#"(ref (pair "a" "b"))"#,
            r#"(new apart (x "a") (y "b"))"#,
            r#"(new labeled (label "a") (value "b"))"#,
        ] {
            assert_eq!(
                OwnerFixture::reached(owner),
                Certainty::InOneOfSeveralParts,
                "{owner}"
            );
        }
    }

    #[test]
    fn a_part_holds_a_loan_that_no_other_part_can_hold_apart() {
        for owner in [
            r#"(pair 1 "b")"#,
            r#"(some "a")"#,
            r#"(new labels (x "a") (y "b"))"#,
            r#"(new labeled (label "a") (value 1))"#,
            "1",
        ] {
            assert_eq!(OwnerFixture::reached(owner), Certainty::Certain, "{owner}");
        }
    }
}
