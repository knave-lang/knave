use super::plan::EmitPlan;
use crate::core::{BindingId, BindingKind, VariantInfo};
use crate::ownership::UntiedArguments;
use crate::types::{
    GenericParam, Type, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf, TypedPattern,
    TypedPatternKind, TypedProgram, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub struct PatternReach<'r, 'p> {
    program: &'p TypedProgram,
    plan: &'r EmitPlan<'p>,
}

struct DeclaredParts<'d> {
    owner: BindingId,
    params: &'d [GenericParam],
    types: Vec<&'d Type>,
}

impl<'d> DeclaredParts<'d> {
    fn parameter_of(&self, part: usize) -> Option<usize> {
        let part = self.types.get(part)?;
        (self.params.iter()).position(|parameter| Self::is_parameter(part, parameter))
    }

    fn is_parameter(part: &Type, parameter: &GenericParam) -> bool {
        matches!(part, Type::Generic(id) if *id == parameter.id)
    }

    fn mentions(ty: &Type, parameter: &GenericParam) -> bool {
        Self::is_parameter(ty, parameter)
            || (ty.parts().into_iter()).any(|part| Self::mentions(part, parameter))
    }
}

impl<'r, 'p> PatternReach<'r, 'p> {
    pub fn new(program: &'p TypedProgram, plan: &'r EmitPlan<'p>) -> Self {
        Self { program, plan }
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
        let (declared, parts) = self.matched_parts(pattern)?;
        let carrying = self.carrying_parameters(value, child, declared.owner)?;
        let binders = parts.iter().zip(&declared.types).map(|(part, ty)| {
            let mut carried = carrying.iter().map(|index| &declared.params[*index]);
            if carried
                .clone()
                .any(|own| DeclaredParts::is_parameter(ty, own))
            {
                self.binders(part, &path[1..])
            } else if carried.any(|own| DeclaredParts::mentions(ty, own)) {
                part.binders()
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
        let BindingKind::Variant(_, VariantInfo { owner, index, .. }) =
            self.program.bindings.get(variant).kind()
        else {
            return None;
        };
        let definition = self.program.declarations.types().enums().get(owner)?;
        Some(DeclaredParts {
            owner,
            params: &definition.params,
            types: definition.variants[index].payload_types(),
        })
    }

    fn struct_parts(self, owner: BindingId) -> Option<DeclaredParts<'p>> {
        let definition = self.program.declarations.types().structs().get(owner)?;
        Some(DeclaredParts {
            owner,
            params: &definition.params,
            types: definition.fields.iter().map(|(_, ty)| ty).collect(),
        })
    }

    fn carrying_parameters(
        self,
        value: &TypedExpr,
        child: &TypedExpr,
        owner: BindingId,
    ) -> Option<Vec<usize>> {
        if !matches!(value.ty, Type::Named(built, _) if built == owner) {
            return None;
        }
        match &value.kind {
            TypedExprKind::Variant(variant, values, order) => {
                self.variant_parameter(*variant, order.field_of(Self::position_of(values, child)?))
            }
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                let values = fields.iter().map(|(_, field)| field);
                let label = &fields[Self::position_of(values, child)?].0;
                self.field_parameter(owner, &label.name)
            }
            TypedExprKind::Call(callee, arguments) => {
                let values = arguments.iter().map(|argument| &argument.value);
                self.called_parameters(callee, Self::position_of(values, child)?)
            }
            _ => None,
        }
    }

    fn variant_parameter(self, variant: BindingId, field: usize) -> Option<Vec<usize>> {
        let parameter = self.variant_parts(variant)?.parameter_of(field)?;
        Some(vec![parameter])
    }

    fn field_parameter(self, owner: BindingId, label: &str) -> Option<Vec<usize>> {
        let definition = self.program.declarations.types().structs().get(owner)?;
        let field = (definition.fields.iter()).position(|(name, _)| name.as_ref() == label)?;
        let parameter = self.struct_parts(owner)?.parameter_of(field)?;
        Some(vec![parameter])
    }

    fn called_parameters(self, callee: &TypedExpr, position: usize) -> Option<Vec<usize>> {
        let TypedExprKind::Leaf(TypedLeaf::Global(callee)) = &callee.kind else {
            return None;
        };
        let scheme = &self.plan.definition(*callee)?.scheme;
        UntiedArguments::result_parts_that_carry(scheme, position)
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
            PatternReach::new(program.program(), &plan)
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
    fn a_part_with_no_type_parameter_of_its_own_reaches_every_name() {
        let value = "(->fixed :one (peek (make-text)) :two 1)";
        assert_eq!(
            PatternFixture::reached("(fixed :one g :two k)", value),
            ["g", "k"]
        );
    }

    #[test]
    fn a_callee_that_links_its_parameters_reaches_every_name() {
        let value = "(linked (peek (make-text)) (fn (t) 1) 2)";
        assert_eq!(PatternFixture::reached("(pair g k)", value), ["g", "k"]);
    }
}
