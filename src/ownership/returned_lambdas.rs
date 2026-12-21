use super::definitions::LocalDefinitions;
use super::lambda_marks::LambdaMarks;
use super::outer_captures::OuterCaptures;
use super::returning::Returning;
use crate::core::BindingId;
use crate::types::{CopyRules, ReturnedValues, TypedExpr, TypedProgram};

pub struct ReturnedLambdas {
    copied: LambdaMarks<Vec<BindingId>>,
}

impl ReturnedLambdas {
    pub fn mark(program: &mut TypedProgram) {
        Self::of(program).copied.write(program, |facts, copied| {
            facts.is_move = true;
            facts.copied_captures.clone_from(copied);
        });
    }

    fn of(program: &TypedProgram) -> Self {
        let values = ReturnedValues::new(program);
        let copy = CopyRules::new(&program.declarations, &program.generics);
        let mut definitions = LocalDefinitions::default();
        let mut returned = Self {
            copied: LambdaMarks::default(),
        };
        for returning in Returning::all_in(program) {
            let closures = values.closures(returning.lambda());
            let owned = definitions.of(returning.lambda());
            let outer = OuterCaptures::new(&owned, &copy);
            returned.record_copied(&returning, &closures, &outer);
        }
        returned
    }

    fn record_copied(
        &mut self,
        returning: &Returning<'_>,
        closures: &[&TypedExpr],
        outer: &OuterCaptures<'_>,
    ) {
        let copying = closures
            .iter()
            .filter_map(|value| Some((value.lambda_value()?, value.span)))
            .filter(|&(closure, made)| !returning.reads_a_change_of(closure, made))
            .map(|(closure, _)| closure)
            .filter(|closure| outer.may_be_copied_by(closure));
        for closure in copying {
            self.copied.insert(closure, outer.copied_by(closure));
        }
    }
}
