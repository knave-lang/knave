use crate::ownership::text::map_queries::MapQueries;
use crate::ownership::text::retyping::calls::passed_text::{LayerRemoval, PassedText};
use crate::ownership::text::retyping::calls::shared_text::SharedText;
use crate::ownership::text::retyping::decided_text::DecidedText;
use crate::ownership::text::retyping::slot_types::SlotTypes;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_program::site::Site;
use crate::ownership::text::text_types::TextTypes;
use crate::types::{CopyRules, Type, TypedExpr, TypedProgram};

pub struct InlineRetyping<'r, 'g> {
    program: &'r TypedProgram,
    slots: SlotTypes<'r, 'g>,
}

impl<'r, 'g> InlineRetyping<'r, 'g> {
    pub fn new(program: &'r TypedProgram, slots: SlotTypes<'r, 'g>) -> Self {
        Self { program, slots }
    }

    pub fn retype(
        &self,
        (call, result): (Site, &mut Type),
        callee: &mut TypedExpr,
        arguments: &mut [PassedText<'_>],
    ) {
        let shared = SlotOwner::shared_text(call);
        let Type::Function(kind, checked, _) = &callee.ty else {
            return;
        };
        if !self.slots.knows(&shared) {
            return;
        }
        let copies = CopyRules::new(&self.program.declarations, &self.program.generics);
        let queries = MapQueries::new(TextTypes::new(self.program)).of(checked);
        let mut parameters = checked.clone();
        for (index, argument) in arguments.iter_mut().enumerate() {
            if let Some(parameter) = parameters.get_mut(index)
                && !queries.contains(&index)
            {
                *parameter = self.parameter(&shared, argument, parameter);
                let wanted = (&*parameter, LayerRemoval::ByDereference);
                argument.pass_to(checked.get(index), wanted, &copies);
            }
        }
        self.view_beside_views(&mut parameters);
        let texts = SharedText::between(checked, &parameters);
        *result = self.result((call, &shared), &texts, result);
        callee.ty = Type::Function(*kind, parameters, Box::new(result.clone()));
    }

    fn view_beside_views(&self, parameters: &mut [Type]) {
        let rows = TextTypes::new(self.program).text_views();
        let viewed: Vec<(usize, Type)> = (parameters.iter().enumerate())
            .filter(|(_, parameter)| matches!(parameter, Type::Named(..)))
            .filter_map(|(index, parameter)| Some((index, rows.viewing(parameter)?.view().clone())))
            .filter(|(_, view)| (parameters.iter()).any(|other| Self::holds(other, view)))
            .collect();
        for (index, view) in viewed {
            parameters[index] = view;
        }
    }

    fn holds(ty: &Type, part: &Type) -> bool {
        ty.without_written_lifetimes() == *part
            || (ty.parts().into_iter()).any(|inner| Self::holds(inner, part))
    }

    pub fn view_query(&self, callee: &mut TypedExpr) {
        if let Type::Function(_, parameters, _) = &mut callee.ty
            && let Some(query) =
                MapQueries::new(TextTypes::new(self.program)).viewed_query(parameters)
        {
            parameters[query] = Type::str_ref();
        }
    }

    fn parameter(&self, shared: &SlotOwner, argument: &PassedText<'_>, checked: &Type) -> Type {
        if DecidedText::of(checked).is_some() {
            self.slots.decided(shared, checked)
        } else {
            argument.held_like(checked)
        }
    }

    fn result(
        &self,
        (call, shared): (Site, &SlotOwner),
        texts: &SharedText,
        checked: &Type,
    ) -> Type {
        if !texts.is_empty() {
            return texts.held_in(checked);
        }
        match DecidedText::of(checked) {
            Some(_) => self.slots.decided(shared, checked),
            None => self.slots.decided(&SlotOwner::Value(call), checked),
        }
    }
}
