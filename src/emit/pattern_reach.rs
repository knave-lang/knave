use super::owner_rules::OwnerRules;
use crate::core::{BindingId, BindingKind, FieldLabel, VariantInfo};
use crate::ownership::UntiedArguments;
use crate::types::{
    GenericParam, Type, TypedArgument, TypedBinder, TypedExpr, TypedExprKind, TypedPattern,
    TypedPatternKind, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub struct PatternReach<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

struct DeclaredParts<'d> {
    params: &'d [GenericParam],
    types: Vec<&'d Type>,
}

impl DeclaredParts<'_> {
    fn with_arguments(&self, arguments: &[Type]) -> Vec<Type> {
        let ids = self.params.iter().map(|parameter| parameter.id);
        let replacements = ids.zip(arguments.iter().cloned()).collect();
        (self.types.iter())
            .map(|declared| declared.substitute(&replacements))
            .collect()
    }

    fn as_declared(&self) -> Vec<Type> {
        self.types.iter().copied().cloned().collect()
    }
}

struct LentPart {
    origin: Type,
    parts: Vec<Type>,
}

impl<'r, 'p> PatternReach<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn binders<'b>(
        self,
        pattern: &'b TypedPattern,
        path: &[&TypedExpr],
    ) -> Vec<&'b TypedBinder> {
        self.reached_binders(pattern, path)
            .unwrap_or_else(|| pattern.binders())
    }

    fn reached_binders<'b>(
        self,
        pattern: &'b TypedPattern,
        path: &[&TypedExpr],
    ) -> Option<Vec<&'b TypedBinder>> {
        let [value, child, ..] = path else {
            return None;
        };
        let (declared, patterns) = self.matched_parts(pattern)?;
        let LentPart { origin, parts } = self.lent_part(value, child, &declared)?;
        let untied = UntiedArguments::new(self.rules.program());
        let binders = patterns.iter().zip(&parts).map(|(pattern, part)| {
            if *part == origin {
                self.binders(pattern, &path[1..])
            } else if untied.may_share_a_borrow(part, &origin) {
                pattern.binders()
            } else {
                Vec::new()
            }
        });
        Some(binders.collect::<Vec<_>>().concat())
    }

    fn matched_parts<'b>(
        self,
        pattern: &'b TypedPattern,
    ) -> Option<(DeclaredParts<'p>, &'b [TypedPattern])> {
        match &pattern.kind {
            TypedPatternKind::Variant(variant, parts) => {
                Some((self.variant_parts(*variant)?, parts))
            }
            TypedPatternKind::Struct(owner, parts) => Some((self.struct_parts(*owner)?, parts)),
            _ => None,
        }
    }

    fn variant_parts(self, variant: BindingId) -> Option<DeclaredParts<'p>> {
        let program = self.rules.program();
        let BindingKind::Variant(_, VariantInfo { owner, index, .. }) =
            program.bindings.get(variant).kind()
        else {
            return None;
        };
        let definition = program.declarations.types().enums().get(owner)?;
        Some(DeclaredParts {
            params: &definition.params,
            types: definition.variants[index].payload_types(),
        })
    }

    fn struct_parts(self, owner: BindingId) -> Option<DeclaredParts<'p>> {
        let types = self.rules.program().declarations.types();
        let definition = types.structs().get(owner)?;
        Some(DeclaredParts {
            params: &definition.params,
            types: definition.fields.iter().map(|(_, ty)| ty).collect(),
        })
    }

    fn lent_part(
        self,
        value: &TypedExpr,
        child: &TypedExpr,
        declared: &DeclaredParts<'_>,
    ) -> Option<LentPart> {
        if let TypedExprKind::Call(callee, arguments) = &value.kind {
            return self.called_part(callee, Self::argument_of(arguments, child)?, declared);
        }
        Some(LentPart {
            origin: self.built_from(value, child)?,
            parts: declared.as_declared(),
        })
    }

    fn built_from(self, value: &TypedExpr, child: &TypedExpr) -> Option<Type> {
        match &value.kind {
            TypedExprKind::Variant(variant, values, order) => {
                let field = order.field_of(Self::position_of(values, child)?);
                self.payload_type(*variant, field)
            }
            TypedExprKind::Struct(TypedStructExpr::New(owner, fields)) => {
                self.field_type(*owner, fields, child)
            }
            _ => None,
        }
    }

    fn payload_type(self, variant: BindingId, field: usize) -> Option<Type> {
        let payload = self.variant_parts(variant)?;
        payload.types.get(field).copied().cloned()
    }

    fn field_type(
        self,
        owner: BindingId,
        fields: &[(FieldLabel, TypedExpr)],
        child: &TypedExpr,
    ) -> Option<Type> {
        let (label, _) = (fields.iter()).find(|(_, value)| std::ptr::eq(value, child))?;
        let types = self.rules.program().declarations.types();
        types.structs().get(owner)?.field(&label.name).cloned()
    }

    fn called_part(
        self,
        callee: &TypedExpr,
        position: usize,
        declared: &DeclaredParts<'_>,
    ) -> Option<LentPart> {
        let scheme = self.rules.signatures().part_naming_scheme(callee)?;
        let result_parts = UntiedArguments::new(self.rules.program()).named_parts(scheme)?;
        Some(LentPart {
            origin: scheme.body.parameters()?.get(position)?.clone(),
            parts: declared.with_arguments(result_parts),
        })
    }

    fn argument_of(arguments: &[TypedArgument], child: &TypedExpr) -> Option<usize> {
        Self::position_of(arguments.iter().map(|argument| &argument.value), child)
    }

    fn position_of<'e>(
        values: impl IntoIterator<Item = &'e TypedExpr>,
        child: &TypedExpr,
    ) -> Option<usize> {
        values
            .into_iter()
            .position(|value| std::ptr::eq(value, child))
    }
}

#[cfg(test)]
mod tests {
    use super::PatternReach;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;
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
            PatternReach::new(&rules)
                .binders(&matched.arms[0].pattern, &path)
                .into_iter()
                .map(|binder| {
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
    fn a_callee_that_links_its_parameters_reaches_every_name() {
        let value = "(linked (peek (make-text)) (fn (t) 1) 2)";
        assert_eq!(PatternFixture::reached("(pair g k)", value), ["g", "k"]);
    }
}
