use super::given_function::GivenFunction;
use super::unnamed_closures::UnnamedClosures;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr};

pub(super) struct HiddenFunctions<'c, 'a> {
    program: &'a TypedProgram,
    closures: &'c mut UnnamedClosures<'a>,
}

impl<'c, 'a> HiddenFunctions<'c, 'a> {
    pub(super) fn new(program: &'a TypedProgram, closures: &'c mut UnnamedClosures<'a>) -> Self {
        Self { program, closures }
    }

    pub(super) fn are_in(&mut self, value: &TypedExpr) -> bool {
        let value = self.named(value);
        let parts = self.held_parts(value);
        self.names_or_writes_one(value)
            || !self.settle_one_type(value, &parts)
                && (parts.into_iter()).any(|part| self.are_in(part))
    }

    fn named<'e>(&mut self, value: &'e TypedExpr) -> &'e TypedExpr
    where
        'a: 'e,
    {
        let bound = match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) if self.closures.coerces(value) => {
                self.closures.bound_value(*local)
            }
            _ => None,
        };
        bound.map_or(value, |bound| self.named(bound))
    }

    fn names_or_writes_one(&mut self, value: &TypedExpr) -> bool {
        let names_or_writes = matches!(
            value.kind,
            TypedExprKind::Fn(_) | TypedExprKind::Leaf(TypedLeaf::Global(..) | TypedLeaf::Rust(_))
        );
        names_or_writes && self.closures.coerces(value)
    }

    fn held_parts<'e>(&self, value: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        match &value.kind {
            TypedExprKind::Control(control) => control.results(),
            TypedExprKind::Borrow(..)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Struct(TypedStructExpr::New(..)) => value.children(),
            TypedExprKind::Call(callee, arguments)
                if self.program.template_borrows.is_template(callee) =>
            {
                (arguments.iter().map(|argument| &argument.value)).collect()
            }
            _ => Vec::new(),
        }
    }

    fn settle_one_type(&mut self, value: &TypedExpr, parts: &[&TypedExpr]) -> bool {
        let given = GivenFunction::new(self.program);
        let functions: Vec<&TypedExpr> = (parts.iter().copied())
            .filter(|part| matches!(part.ty, Type::Function(..)))
            .map(|part| self.named(part))
            .collect();
        Self::count_different(&functions) > Self::places(&value.ty)
            && !(functions.into_iter()).any(|part| given.takes_its_type_from_the_call(part))
    }

    fn count_different(functions: &[&TypedExpr]) -> usize {
        (functions.iter().enumerate())
            .filter(|(position, function)| {
                !(functions[..*position].iter()).any(|earlier| Self::name_one(earlier, function))
            })
            .count()
    }

    fn name_one(earlier: &TypedExpr, later: &TypedExpr) -> bool {
        match (&earlier.kind, &later.kind) {
            (
                TypedExprKind::Leaf(TypedLeaf::Global(earlier, _)),
                TypedExprKind::Leaf(TypedLeaf::Global(later, _)),
            ) => earlier == later,
            _ => std::ptr::eq(earlier, later),
        }
    }

    fn places(ty: &Type) -> usize {
        match ty {
            Type::Function(..) => 1,
            _ => ty.parts().len(),
        }
    }
}
