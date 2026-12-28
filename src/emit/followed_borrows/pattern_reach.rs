use crate::ownership::{CarriedDefinition, CarriedType};
use crate::types::{TypedBinder, TypedPattern, TypedPatternKind, TypedProgram};

#[derive(Clone, Copy)]
pub struct PatternReach<'p> {
    program: &'p TypedProgram,
}

impl<'p> PatternReach<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn binders(
        self,
        pattern: &TypedPattern,
        carried: CarriedType,
    ) -> Vec<(&TypedBinder, CarriedType)> {
        match (&pattern.kind, &carried) {
            (_, CarriedType::Free) => Vec::new(),
            (TypedPatternKind::Bind(binder), _) => vec![(binder, carried)],
            (_, CarriedType::Reference(place)) => self.lent_binders(pattern, place),
            (TypedPatternKind::Variant(variant, patterns), CarriedType::Named(_)) => {
                let definition = CarriedDefinition::of_variant(self.program, *variant);
                self.part_binders(definition, patterns, &carried)
            }
            (TypedPatternKind::Struct(owner, patterns), CarriedType::Named(_)) => {
                let definition = CarriedDefinition::of_struct(self.program, *owner);
                self.part_binders(definition, patterns, &carried)
            }
            _ => Self::whole_binders(pattern),
        }
    }

    fn lent_binders<'b>(
        self,
        pattern: &'b TypedPattern,
        place: &CarriedType,
    ) -> Vec<(&'b TypedBinder, CarriedType)> {
        let held = self.binders(pattern, place.clone());
        (pattern.binders().into_iter())
            .map(|binder| {
                let part = (held.iter())
                    .find(|(name, _)| name.binding == binder.binding)
                    .map_or(CarriedType::Free, |(_, part)| part.clone());
                (binder, part.borrowed())
            })
            .collect()
    }

    fn part_binders<'b>(
        self,
        definition: Option<CarriedDefinition<'_>>,
        patterns: &'b [TypedPattern],
        carried: &CarriedType,
    ) -> Vec<(&'b TypedBinder, CarriedType)> {
        let fields = definition.map(|definition| definition.fields_of(carried));
        (patterns.iter().zip(fields.into_iter().flatten()))
            .flat_map(|(pattern, field)| self.binders(pattern, field))
            .collect()
    }

    fn whole_binders(pattern: &TypedPattern) -> Vec<(&TypedBinder, CarriedType)> {
        (pattern.binders().into_iter())
            .map(|binder| (binder, CarriedType::Whole))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::PatternReach;
    use crate::emit::followed_borrows::ClosureSearch;
    use crate::emit::followed_borrows::{CarriedStep, PlaceUse};
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;
    use crate::ownership::CarriedType;
    use crate::types::{TypedControl, TypedExpr, TypedExprKind, TypedMatch};

    struct PatternFixture {
        program: TestProgram,
    }

    impl PatternFixture {
        const BORROWED: &'static str = "(peek (make-text))";
        const DECLARATIONS: &'static str = "
            (type make-text (fn () string))
            (defn make-text () (str \"a\"))
            (type peek (fn ((ref string)) (ref string)))
            (defn peek (t) t)
            (defstruct (both a b) :one a :two b)
            (defstruct (twice a) :one a :two a)
            (defstruct (listed a b) :one a :many (vec a) :two b)
            (defstruct fixed :one (ref string) :two int)
            (defstruct shared :one (ref string) :two (ref string))
            (defstruct mixed :one (ref string) :two (ref str))
            (def lines-and (rust \"({1}.lines(), {1}, {0}).0\" (where (a 'b)
              (fn (a (ref 'b str)) (pair (iterator (ref 'b str)) (ref 'b str))))))
            (defstruct (apart 'a 'b) :one (ref 'a string) :two (ref 'b string))
            (type split (where ('a 'b)
              (fn ((ref 'a string) (ref 'b str)) (pair (ref 'a string) (ref 'b str)))))
            (defn split (one two) (pair one two))
            (def split-in-rust (rust \"({0}, {1})\" (where ('a 'b)
              (fn ((ref 'a string) (ref 'b str)) (pair (ref 'a string) (ref 'b str))))))
            (type chosen (fn () (fn ((ref string) (ref str)) (pair (ref string) (ref str)))))
            (defn chosen () split)
            (defenum (cases a b) (built :one a :two b))
            (type linked (where (a b) (fn (a (fn (a) b) b) (pair a b))))
            (defn linked (one make two) (pair one two))";

        fn new(pattern: &str, value: &str) -> Self {
            Self {
                program: TestProgram::new(
                    format!(
                        "{}
                     (defn build ()
                       (local x (let-match ({pattern} {value}) 1))
                       x)
                     (defn main () (println (build)))",
                        Self::DECLARATIONS
                    )
                    .leak(),
                ),
            }
        }

        fn reached(pattern: &str, value: &str) -> Vec<String> {
            let fixture = Self::new(pattern, value);
            let program = &fixture.program;
            let local = program.last_let_value("build");
            let matched = Self::matched(local).expect("the local's value holds a match");
            let path = fixture.path_to(&matched.value);
            let plan = program.plan();
            let rules = OwnerRules::new(program.program(), &plan, local);
            let closures = ClosureSearch::new(&rules);
            let carried = (path.windows(2).rev()).fold(CarriedType::Whole, |carried, step| {
                CarriedStep::new(closures.functions(), PlaceUse::Read)
                    .into_parent(step[0], step[1], carried)
            });
            PatternReach::new(program.program())
                .binders(&matched.arms[0].pattern, carried)
                .into_iter()
                .map(|(binder, _)| {
                    program
                        .program()
                        .bindings
                        .get(binder.binding)
                        .name()
                        .to_string()
                })
                .collect()
        }

        fn matched(expr: &TypedExpr) -> Option<&TypedMatch> {
            match &expr.kind {
                TypedExprKind::Control(TypedControl::Match(matched)) => Some(matched),
                _ => expr.children().into_iter().find_map(Self::matched),
            }
        }

        fn path_to<'e>(&self, expr: &'e TypedExpr) -> Vec<&'e TypedExpr> {
            if self.program.text(expr) == Self::BORROWED {
                return vec![expr];
            }
            let paths = expr.children().into_iter().map(|child| self.path_to(child));
            let below = paths.into_iter().find(|path| !path.is_empty());
            below.map_or_else(Vec::new, |below| [vec![expr], below].concat())
        }
    }

    #[test]
    fn a_part_of_a_pair_reaches_its_own_name() {
        let value = "(pair (peek (make-text)) 1)";
        assert_eq!(PatternFixture::reached("(pair g k)", value), ["g"]);
    }

    #[test]
    fn a_nested_part_reaches_its_own_name() {
        let value = "(pair (pair 2 (peek (make-text))) 1)";
        assert_eq!(PatternFixture::reached("(pair (pair i g) k)", value), ["g"]);
    }

    #[test]
    fn a_field_reaches_its_own_name_in_any_order() {
        let structure = "(->both :two 1 :one (peek (make-text)))";
        assert_eq!(
            PatternFixture::reached("(both :one g :two k)", structure),
            ["g"]
        );
        let variant = "(cases/built :two 1 :one (peek (make-text)))";
        assert_eq!(
            PatternFixture::reached("(cases/built :one g :two k)", variant),
            ["g"]
        );
    }

    #[test]
    fn a_part_reaches_every_name_of_its_type_parameter() {
        let twice = "(->twice :one (peek (make-text)) :two (peek (ref (str \"b\"))))";
        assert_eq!(
            PatternFixture::reached("(twice :one g :two k)", twice),
            ["g", "k"]
        );
        let listed = "(->listed :one (peek (make-text)) :many (vec) :two 1)";
        assert_eq!(
            PatternFixture::reached("(listed :one g :many m :two k)", listed),
            ["g", "m"]
        );
    }

    #[test]
    fn a_part_of_a_written_type_reaches_the_names_that_may_share_its_lifetime() {
        let fixed = "(->fixed :one (peek (make-text)) :two 1)";
        assert_eq!(
            PatternFixture::reached("(fixed :one g :two k)", fixed),
            ["g"]
        );
        let shared = "(->shared :one (peek (make-text)) :two (peek (ref (str \"b\"))))";
        assert_eq!(
            PatternFixture::reached("(shared :one g :two k)", shared),
            ["g", "k"]
        );
        let apart = "(->apart :one (peek (make-text)) :two (peek (ref (str \"b\"))))";
        assert_eq!(
            PatternFixture::reached("(apart :one g :two k)", apart),
            ["g"]
        );
    }

    #[test]
    fn a_result_that_names_each_part_reaches_the_part_of_the_argument() {
        for callee in ["split", "split-in-rust"] {
            let first = format!("({callee} (peek (make-text)) \"s\")");
            assert_eq!(PatternFixture::reached("(pair g k)", &first), ["g"]);
            let second = format!("({callee} (ref (str \"s\")) (peek (make-text)))");
            assert_eq!(PatternFixture::reached("(pair g k)", &second), ["k"]);
        }
    }

    #[test]
    fn a_part_reaches_the_name_of_another_type_that_shares_its_unnamed_lifetime() {
        let mixed = "(->mixed :one (peek (make-text)) :two \"b\")";
        assert_eq!(
            PatternFixture::reached("(mixed :one g :two k)", mixed),
            ["g", "k"]
        );
    }

    #[test]
    fn an_iterator_part_reaches_the_name_of_an_argument_that_it_may_capture() {
        let value = "(lines-and (peek (make-text)) \"b\")";
        assert_eq!(PatternFixture::reached("(pair g k)", value), ["g"]);
    }

    #[test]
    fn a_callee_that_is_no_named_function_reaches_every_name() {
        let value = "((chosen) (peek (make-text)) \"s\")";
        assert_eq!(PatternFixture::reached("(pair g k)", value), ["g", "k"]);
    }

    #[test]
    fn a_callee_reaches_the_names_that_its_function_argument_links() {
        let returning = "(linked (peek (make-text)) (fn (t) t) (peek (make-text)))";
        assert_eq!(PatternFixture::reached("(pair g k)", returning), ["g", "k"]);
        let reading = "(linked (peek (make-text)) (fn (t) 1) 2)";
        assert_eq!(PatternFixture::reached("(pair g k)", reading), ["g"]);
    }
}
