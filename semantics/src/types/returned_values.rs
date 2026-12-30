use rustc_hash::FxHashMap;

use super::{
    Pipelines, Type, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};
use crate::core::BindingId;

type Lets<'e> = FxHashMap<BindingId, &'e TypedExpr>;

#[derive(Clone, Copy)]
pub enum ReturnedFrom<'e> {
    Value(&'e TypedExpr),
    Body(&'e TypedBlock),
}

pub struct ReturnedValues<'p> {
    program: &'p TypedProgram,
}

impl<'p> ReturnedValues<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn closures<'e>(&self, lambda: &'e TypedLambda) -> Vec<&'e TypedExpr> {
        if !self.may_return_a_closure(lambda) {
            return Vec::new();
        }
        let mut values = self.function_values(lambda);
        values.retain(|value| matches!(value.kind, TypedExprKind::Fn(_)));
        values
    }

    fn may_return_a_closure(&self, lambda: &TypedLambda) -> bool {
        lambda
            .body
            .tail()
            .is_some_and(|tail| self.may_hold_closure(&tail.ty))
    }

    fn function_values<'e>(&self, lambda: &'e TypedLambda) -> Vec<&'e TypedExpr> {
        let mut values = Vec::new();
        Self::visit_block(&lambda.body, Lets::default(), &mut |value, lets| {
            self.collect_function_values(value, lets, &mut values);
        });
        values
    }

    pub fn visit_values<'e>(&self, body: &'e TypedBlock, mut visit: impl FnMut(&'e TypedExpr)) {
        Self::visit_block(body, Lets::default(), &mut |value, _| visit(value));
    }

    pub fn of_value<'e>(&self, value: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        let mut values = Vec::new();
        Self::visit_value(value, &Lets::default(), &mut |value, _| values.push(value));
        values
    }

    pub fn mutable_places_of(value: &TypedExpr) -> Vec<&TypedExpr> {
        let mut places = Vec::new();
        Self::visit_value(value, &Lets::default(), &mut |returned, _| {
            if matches!(returned.ty, Type::Mut(..)) && returned.is_place() {
                places.push(returned);
            }
        });
        places
    }

    pub fn through_locals_and_parts<'e>(
        &self,
        returned: ReturnedFrom<'e>,
        parts_of: impl Fn(&'e TypedExpr) -> Vec<&'e TypedExpr>,
    ) -> Vec<&'e TypedExpr> {
        let mut values = Vec::new();
        let mut pending = Self::returned_from(returned);
        while let Some((next, lets)) = pending.pop() {
            Self::visit_value(next, &lets, &mut |reached, lets| {
                if let Some(bound) = Self::bound_local(reached, lets) {
                    pending.push((bound, lets.clone()));
                } else {
                    values.push(reached);
                    pending.extend(
                        parts_of(reached)
                            .into_iter()
                            .map(|part| (part, lets.clone())),
                    );
                }
            });
        }
        values
    }

    fn returned_from<'e>(returned: ReturnedFrom<'e>) -> Vec<(&'e TypedExpr, Lets<'e>)> {
        let mut values = Vec::new();
        let mut visit = |value, lets: &Lets<'e>| values.push((value, lets.clone()));
        match returned {
            ReturnedFrom::Value(value) => visit(value, &Lets::default()),
            ReturnedFrom::Body(body) => Self::visit_block(body, Lets::default(), &mut visit),
        }
        values
    }

    fn bound_local<'e>(value: &TypedExpr, lets: &Lets<'e>) -> Option<&'e TypedExpr> {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => lets.get(&binding).copied(),
            _ => None,
        }
    }

    pub fn chosen_values<'e>(&self, value: &'e TypedExpr) -> Option<Vec<&'e TypedExpr>> {
        let chosen = self.of_value(value);
        let is_its_own_value = matches!(chosen.as_slice(), [only] if std::ptr::eq(*only, value));
        (!is_its_own_value).then_some(chosen)
    }

    fn visit_block<'e>(
        block: &'e TypedBlock,
        mut lets: Lets<'e>,
        visit: &mut impl FnMut(&'e TypedExpr, &Lets<'e>),
    ) {
        for item in &block.items {
            if let TypedBodyItem::Let(binder, value) = item {
                lets.insert(binder.binding, value);
            }
        }
        if let Some(tail) = block.tail() {
            Self::visit_value(tail, &lets, visit);
        }
    }

    fn visit_value<'e>(
        value: &'e TypedExpr,
        lets: &Lets<'e>,
        visit: &mut impl FnMut(&'e TypedExpr, &Lets<'e>),
    ) {
        match &value.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => {
                Self::visit_block(block, lets.clone(), visit);
            }
            TypedExprKind::Control(TypedControl::If(_, then, otherwise)) => {
                Self::visit_value(then, lets, visit);
                Self::visit_value(otherwise, lets, visit);
            }
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                for arm in &matched.arms {
                    Self::visit_block(&arm.body, lets.clone(), visit);
                }
            }
            TypedExprKind::Call(callee, arguments)
                if let TypedExprKind::Fn(body) = &callee.kind =>
            {
                Self::visit_block(&body.body, Self::bind_loop(body, arguments, lets), visit);
            }
            TypedExprKind::Leaf(_)
            | TypedExprKind::Fn(_)
            | TypedExprKind::Call(..)
            | TypedExprKind::Recur(_)
            | TypedExprKind::Try { .. }
            | TypedExprKind::Infer(_)
            | TypedExprKind::Borrow(..)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Struct(_)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Assoc(..)
            | TypedExprKind::Assign(_)
            | TypedExprKind::TraitObject(..) => visit(value, lets),
        }
    }

    fn bind_loop<'e>(
        body: &'e TypedLambda,
        arguments: &'e [TypedArgument],
        lets: &Lets<'e>,
    ) -> Lets<'e> {
        let mut bound = lets.clone();
        for (param, argument) in body.params.iter().zip(arguments) {
            bound.insert(param.binding, &argument.value);
        }
        bound
    }

    fn collect_function_values<'e>(
        &self,
        value: &'e TypedExpr,
        lets: &Lets<'e>,
        values: &mut Vec<&'e TypedExpr>,
    ) {
        match &value.kind {
            TypedExprKind::Fn(_) => {
                values.push(value);
                self.collect_captured(value, lets, values);
            }
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) if lets.contains_key(binding) => {
                self.collect_function_values(lets[binding], lets, values);
            }
            TypedExprKind::Leaf(TypedLeaf::Local(_)) if matches!(value.ty, Type::Function(..)) => {
                values.push(value);
            }
            _ if self.may_hold_closure(&value.ty) => {
                for child in value.children() {
                    self.collect_function_values(child, lets, values);
                }
            }
            _ => {}
        }
    }

    fn collect_captured<'e>(
        &self,
        closure: &'e TypedExpr,
        lets: &Lets<'e>,
        values: &mut Vec<&'e TypedExpr>,
    ) {
        for child in closure.children() {
            match &child.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(binding)) if lets.contains_key(binding) => {
                    self.collect_function_values(lets[binding], lets, values);
                }
                _ => self.collect_captured(child, lets, values),
            }
        }
    }

    fn may_hold_closure(&self, ty: &Type) -> bool {
        Pipelines::new(self.program.declarations.types().rust_types()).may_hold_a_closure(ty)
    }
}

#[cfg(test)]
mod tests {
    use super::ReturnedValues;
    use crate::typed_fixtures::{TypedProgramFixture, TypedSource};
    use crate::types::{TypedExpr, TypedExprKind, TypedProgram};

    struct ChoosingFixture {
        program: TypedProgram,
    }

    impl ChoosingFixture {
        const SOURCE: &str = "
            (defn branch (c) (if c 1 2))
            (defn arms (o) (match o ((some n) n) (none 0)))
            (defn block (n) (do (println n) n))
            (defn looped (n) (loop (i n) (if (> i 0) (recur (- i 1)) i)))
            (defn called (n) (+ n 1))
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TypedSource::expand(Self::SOURCE).typed(),
            }
        }

        fn tail(&self, function: &str) -> &TypedExpr {
            self.program
                .modules
                .iter()
                .flat_map(|module| &module.definitions)
                .filter(|definition| {
                    self.program.bindings.get(definition.binding).name() == function
                })
                .find_map(|definition| match &definition.value.kind {
                    TypedExprKind::Fn(lambda) => lambda.body.tail(),
                    _ => None,
                })
                .expect("the function returns a value")
        }

        fn chooses_other_values(&self, function: &str) -> bool {
            let value = self.tail(function);
            ReturnedValues::new(&self.program)
                .chosen_values(value)
                .is_some_and(|chosen| chosen.iter().all(|other| !std::ptr::eq(*other, value)))
        }
    }

    #[test]
    fn each_form_that_chooses_its_value_chooses_other_expressions() {
        let fixture = ChoosingFixture::new();
        for function in ["branch", "arms", "block", "looped"] {
            assert!(fixture.chooses_other_values(function), "{function}");
        }
    }

    #[test]
    fn a_call_chooses_no_value() {
        let fixture = ChoosingFixture::new();
        let value = fixture.tail("called");
        assert!(
            ReturnedValues::new(&fixture.program)
                .chosen_values(value)
                .is_none()
        );
    }

    struct ReturnedPlaces;

    impl ReturnedPlaces {
        fn of(value: &str) -> Vec<String> {
            Self::of_a_result("(mut (vec int))", value)
        }

        fn of_a_result(ty: &str, value: &str) -> Vec<String> {
            let fixture = TypedProgramFixture::new(&format!(
                "(type same! (fn ((mut (vec int))) (mut (vec int))))
                 (defn same! (xs) xs)
                 (type kept! (fn ((mut (vec int)) (mut (vec int)) int) {ty}))
                 (defn kept! (w k n) {value})"
            ));
            let bindings = &fixture.program().bindings;
            let body = fixture.lambda("kept!").body.tail().expect("a tail");
            (ReturnedValues::mutable_places_of(body).into_iter())
                .map(|returned| returned.place_root().expect("a place"))
                .map(|root| bindings.get(root).name().to_string())
                .collect()
        }
    }

    #[test]
    fn each_branch_returns_its_mutable_place() {
        for (value, places) in [
            ("(if (> n 1) k w)", vec!["k", "w"]),
            ("(match n (1 k) (_ (if (> n 5) w k)))", vec!["k", "w", "k"]),
            ("(cond ((> n 5) k) (else w))", vec!["k", "w"]),
        ] {
            assert_eq!(ReturnedPlaces::of(value), places, "{value}");
        }
    }

    #[test]
    fn a_block_a_closure_and_a_loop_return_the_mutable_place_at_their_end() {
        for (value, place) in [
            ("w", "w"),
            ("(do (push! k 1) (do w))", "w"),
            ("(do (local m w) m)", "m"),
            ("((fn () (do w)))", "w"),
            ("(let (m w) m)", "m"),
            ("(loop (i 0 m w) (if (> i n) m (recur (+ i 1) m)))", "m"),
        ] {
            assert_eq!(ReturnedPlaces::of(value), [place], "{value}");
        }
    }

    #[test]
    fn a_call_and_a_value_that_is_no_mut_borrow_return_no_mutable_place() {
        assert!(ReturnedPlaces::of("(if (> n 1) (same! k) (same! w))").is_empty());
        assert!(ReturnedPlaces::of_a_result("int", "(if (> n 1) n 2)").is_empty());
    }
}
