use super::called_template::CalledTemplate;
use super::let_values::LetValues;
use super::map_lookups::MapLookups;
use crate::ownership::loans::type_variables::HeldBorrows;
use crate::types::{
    PassedCall, PositionTie, SyntheticTemplate, TemplateTies, Type, TypedExpr, TypedProgram,
};

const COLLECTION: usize = 0;

pub struct TemplateCallTies<'p> {
    borrows: HeldBorrows<'p>,
    lookups: MapLookups<'p>,
}

impl<'p> TemplateCallTies<'p> {
    pub fn new(program: &'p TypedProgram, lets: &'p LetValues<'p>) -> Self {
        Self {
            borrows: HeldBorrows::new(program),
            lookups: MapLookups::new(lets),
        }
    }

    pub fn whole(&self, call: PassedCall<'_>, ties: TemplateTies) -> TemplateTies {
        let Type::Function(_, parameters, result) = &call.callee.ty else {
            return ties;
        };
        let whole = ties.keeping(|position, tie| {
            self.result_keeps_every_borrow(result, &parameters[position], tie)
                || (self.lookups).take_every_borrow(call.callee, &call.arguments[position])
        });
        Self::with_borrow_of_the_collection(call.callee, &ties, whole)
    }

    fn result_keeps_every_borrow(&self, result: &Type, parameter: &Type, tie: PositionTie) -> bool {
        match (parameter, tie) {
            (Type::Ref(_, referent) | Type::Mut(_, referent), PositionTie::HeldBeneath) => {
                self.borrows.all_behind_fit_in(result, referent)
            }
            _ => self.borrows.all_fit_in(result, parameter),
        }
    }

    fn with_borrow_of_the_collection(
        callee: &TypedExpr,
        ties: &TemplateTies,
        whole: TemplateTies,
    ) -> TemplateTies {
        let is_cut = ties.tie_at(COLLECTION) == Some(PositionTie::Lent)
            && whole.tie_at(COLLECTION).is_none();
        if is_cut && Self::is_written_by_the_compiler(callee) {
            whole.with_outermost(COLLECTION)
        } else {
            whole
        }
    }

    fn is_written_by_the_compiler(callee: &TypedExpr) -> bool {
        CalledTemplate::of(callee)
            .is_some_and(|template| SyntheticTemplate::named(&template.template).is_some())
    }
}
