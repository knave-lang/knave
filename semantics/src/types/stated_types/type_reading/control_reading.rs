use super::value_reader::ValueReader;
use crate::types::stated_types::stating_rules::StatingRules;
use crate::types::ty::Type;
use crate::types::typed::{
    TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedMatch,
};

pub(super) struct ControlReading<'t, V> {
    reading: &'t mut V,
}

impl<'t, 'r, V: ValueReader<'r>> ControlReading<'t, V> {
    pub(super) fn new(reading: &'t mut V) -> Self {
        Self { reading }
    }

    pub(super) fn read(&mut self, expr: &TypedExpr, control: &TypedControl) -> Type {
        if let Some(literal) = self.reading.state().rules.literal_that_replaces(expr) {
            return self.reading.read(literal);
        }
        match control {
            TypedControl::Block(block) => self.block(block),
            TypedControl::If(test, then, otherwise) => {
                self.reading.read(test);
                let then = self.reading.read(then);
                let otherwise = self.reading.read(otherwise);
                self.reading.meet(&then, &otherwise);
                then
            }
            TypedControl::Match(matched) => self.matched(matched, &expr.ty),
        }
    }

    fn matched(&mut self, matched: &TypedMatch, ty: &Type) -> Type {
        let value = self.reading.read(&matched.value);
        let result = self.reading.state().open.holes.opened(ty);
        for arm in &matched.arms {
            self.reading.name_parts(&arm.pattern, &value);
            let given = self.block(&arm.body);
            self.reading.meet(&result, &given);
        }
        result
    }

    pub(super) fn looped_block(&mut self, body: &TypedBlock, parameters: Vec<Type>) -> Type {
        self.reading.state().rounds.push(parameters);
        let result = self.block(body);
        self.reading.state().rounds.pop();
        result
    }

    fn block(&mut self, block: &TypedBlock) -> Type {
        let mut last = Type::unit();
        for item in &block.items {
            last = match item {
                TypedBodyItem::Let(binder, value) => self.binding(binder, value),
                TypedBodyItem::Expr(value) => self.reading.read(value),
            };
        }
        last
    }

    fn binding(&mut self, binder: &TypedBinder, value: &TypedExpr) -> Type {
        let read = self.reading.read(value);
        let bound = if self
            .reading
            .state()
            .rules
            .let_states_its_type(binder, value)
        {
            self.reading.meet(&binder.ty, &read);
            binder.ty.clone()
        } else {
            read
        };
        self.reading.state().locals.insert(binder.binding, bound);
        Type::unit()
    }
}
