use crate::core::{
    CollectionForm, Expr, ExprKind, KeyedPath, MapOperation, PathStep, Push, StructExpr,
};
use crate::diagnostic::Diagnostic;
use crate::expand::Expander;
use crate::expand::form_records::reach_record::Used;
use crate::expand::shape::Shape;
use crate::reader::Form;

pub(super) struct CollectionLowering<'e, 'x> {
    expander: &'e mut Expander<'x>,
}

impl<'e, 'x> CollectionLowering<'e, 'x> {
    const MINIMUM_KEYED_FORM_LENGTH: usize = 3;

    pub(super) fn new(expander: &'e mut Expander<'x>) -> Self {
        Self { expander }
    }

    pub(super) fn lower(
        &mut self,
        form: CollectionForm,
        shape: &Shape,
    ) -> Result<ExprKind, Diagnostic> {
        match form {
            CollectionForm::Assoc => self.keyed(shape).map(ExprKind::Assoc),
            CollectionForm::MapAt => self.map_at(shape),
            CollectionForm::PushAt => self.push_at(shape),
            CollectionForm::SetAt => {
                let path = self.keyed(shape)?;
                Ok(ExprKind::SetAt(Self::with_leading_fields_in_the_place(
                    path,
                )))
            }
        }
    }

    fn keyed(&mut self, shape: &Shape) -> Result<KeyedPath, Diagnostic> {
        let items = shape.at_least(Self::MINIMUM_KEYED_FORM_LENGTH)?;
        let last = items.len() - 1;
        let value = self.expander.lower_expr(&items[1])?;
        let steps = (items[2..last].iter())
            .map(|step| self.step(step))
            .collect::<Result<_, _>>()?;
        Ok(KeyedPath {
            value: Box::new(value),
            steps,
            item: Box::new(self.expander.lower_expr(&items[last])?),
        })
    }

    fn step(&mut self, step: &Form) -> Result<PathStep, Diagnostic> {
        match self.expander.field_labels().keyword(step) {
            Some(label) => {
                (self.expander.records.reach).note(Used::Field(&label.name));
                Ok(PathStep::Field(label))
            }
            None => self.expander.lower_expr(step).map(PathStep::Key),
        }
    }

    fn with_leading_fields_in_the_place(path: KeyedPath) -> KeyedPath {
        let mut steps = path.steps.into_iter().peekable();
        let mut place = path.value;
        while let Some(PathStep::Field(label)) =
            steps.next_if(|step| matches!(step, PathStep::Field(_)))
        {
            let span = label.span;
            let read = ExprKind::Struct(StructExpr::Field(place, label));
            place = Box::new(Expr::new(read, span));
        }
        KeyedPath {
            value: place,
            steps: steps.collect(),
            item: path.item,
        }
    }

    fn map_at(&mut self, shape: &Shape) -> Result<ExprKind, Diagnostic> {
        let items = shape.at_least(3)?;
        let operation = items[1]
            .as_symbol()
            .and_then(|symbol| MapOperation::of(symbol.name()))
            .ok_or_else(|| shape.malformed(&items[1]))?;
        let value = self.expander.lower_expr(&items[2])?;
        let arguments = self.expressions(&items[3..])?;
        Ok(ExprKind::MapAt(operation, Box::new(value), arguments))
    }

    fn push_at(&mut self, shape: &Shape) -> Result<ExprKind, Diagnostic> {
        let items = shape.exactly(3)?;
        let target = self.expander.lower_expr(&items[1])?;
        let item = self.expander.lower_expr(&items[2])?;
        Ok(ExprKind::PushAt(Push {
            target: Box::new(target),
            item: Box::new(item),
        }))
    }

    fn expressions(&mut self, forms: &[Form]) -> Result<Vec<Expr>, Diagnostic> {
        forms
            .iter()
            .map(|form| self.expander.lower_expr(form))
            .collect()
    }
}
