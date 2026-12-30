use super::declared_lifetimes::DeclaredLifetimes;
use crate::core::BindingId;
use crate::ownership::loans::BorrowHoldingTypes;
use crate::types::{CopyRules, Pipelines, Type, TypedProgram};

pub struct ReadableParts<'t, 'p> {
    program: &'p TypedProgram,
    holding: &'t BorrowHoldingTypes<'p>,
    pipelines: Pipelines<'p>,
    lifetimes: DeclaredLifetimes<'p>,
    copy: CopyRules<'p>,
}

impl<'t, 'p> ReadableParts<'t, 'p> {
    pub fn new(program: &'p TypedProgram, holding: &'t BorrowHoldingTypes<'p>) -> Self {
        Self {
            program,
            holding,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            lifetimes: DeclaredLifetimes::new(program),
            copy: CopyRules::new(&program.declarations, &program.generics),
        }
    }

    pub fn are_several_in(&self, ty: &Type) -> bool {
        self.count(ty) > 1
    }

    fn count(&self, ty: &Type) -> usize {
        match ty {
            _ if !self.holding.include(ty) => usize::from(self.is_readable(ty)),
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.count(inner).max(1),
            Type::Named(name, arguments) if !self.pipelines.is_pipeline(ty) => {
                let in_arguments: usize =
                    arguments.iter().map(|argument| self.count(argument)).sum();
                self.declared_parts(*name) + in_arguments
            }
            _ => 1,
        }
    }

    fn is_readable(&self, ty: &Type) -> bool {
        self.holding.include(ty) || !self.copy.is_copy(ty)
    }

    fn declared_parts(&self, name: BindingId) -> usize {
        self.lifetimes
            .count(name)
            .max(self.fields_beside_the_first(name))
            .max(self.payloads_without_a_variable(name))
    }

    fn fields_beside_the_first(&self, name: BindingId) -> usize {
        let structs = self.program.declarations.types().structs();
        (structs.get(name)).map_or(0, |found| found.fields.len().saturating_sub(1))
    }

    fn payloads_without_a_variable(&self, name: BindingId) -> usize {
        let enums = self.program.declarations.types().enums();
        enums.get(name).map_or(0, |found| {
            (found.payload_types())
                .filter(|payload| !matches!(payload, Type::Generic(_)) && self.is_readable(payload))
                .count()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{BorrowHoldingTypes, ReadableParts};
    use crate::typed_fixtures::TypedProgramFixture;

    struct WrittenType;

    impl WrittenType {
        const DECLARATIONS: &str = "
            (defstruct (title 'a) :text (ref 'a str))
            (defstruct (halves 'a 'b) :both (pair (ref 'a str) (ref 'b str)))
            (defstruct (labeled 'a) :text (ref 'a str) :id int :size int)
            (defenum (tagged 'a) (named (ref 'a str)) (blank))
            (defenum (either-half 'a 'b) (both-halves (pair (ref 'a str) (ref 'b str))) (neither))
            (defenum (spoken 'a) (said (ref 'a str)) (sung (ref 'a str)))";

        fn has_several_readable_parts(ty: &str) -> bool {
            let source = format!("{} (defn probe ((value {ty})) 1)", Self::DECLARATIONS);
            let fixture = TypedProgramFixture::new(&source);
            let holding = BorrowHoldingTypes::new(fixture.program());
            let parts = ReadableParts::new(fixture.program(), &holding);
            parts.are_several_in(&fixture.lambda("probe").params[0].ty)
        }
    }

    #[test]
    fn a_type_with_one_part_that_lends_has_no_other() {
        for ty in [
            "(ref string)",
            "(pair (ref string) int)",
            "(option (ref string))",
            "(vec (fn (int) int))",
            "title",
            "tagged",
        ] {
            assert!(!WrittenType::has_several_readable_parts(ty), "{ty}");
        }
    }

    #[test]
    fn each_part_that_lends_or_moves_is_counted() {
        for ty in [
            "(pair (ref string) (ref string))",
            "(pair (ref string) string)",
            "(pair (fn (int) int) (ref string))",
            "(pair (iterator int) (ref string))",
            "(ref (pair (ref string) (ref string)))",
        ] {
            assert!(WrittenType::has_several_readable_parts(ty), "{ty}");
        }
    }

    #[test]
    fn the_lifetimes_fields_and_payloads_of_a_declared_type_are_counted() {
        for ty in ["halves", "labeled", "either-half", "spoken"] {
            assert!(WrittenType::has_several_readable_parts(ty), "{ty}");
        }
    }
}
