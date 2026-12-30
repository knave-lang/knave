use crate::ownership::text::text_types::TextTypes;
use crate::types::{AccessStep, Type, TypedAssignment};

pub struct AssignmentRetyping<'p> {
    types: TextTypes<'p>,
}

impl<'p> AssignmentRetyping<'p> {
    pub fn new(types: TextTypes<'p>) -> Self {
        Self { types }
    }

    pub fn view_queries(&self, assignment: &mut TypedAssignment) {
        let queries = self.viewed_queries(assignment);
        if let Type::Function(_, parameters, _) = &mut assignment.template.ty {
            for query in queries {
                parameters[query] = Type::str_ref();
            }
        }
    }

    fn viewed_queries(&self, assignment: &TypedAssignment) -> Vec<usize> {
        let mut viewed = Vec::new();
        let mut place = Some(
            assignment.arguments[TypedAssignment::PLACE_POSITION]
                .value
                .ty
                .clone(),
        );
        for step in assignment.path.steps() {
            let Some(held) = place else { break };
            if let AccessStep::MapKey(query) = step
                && self.has_view_keys(&held)
            {
                viewed.push(*query);
            }
            place = self.part(&held, step);
        }
        viewed
    }

    fn has_view_keys(&self, map: &Type) -> bool {
        (self.types.map_key_of(map.referent()))
            .is_some_and(|key| key.without_written_lifetimes() == Type::str_ref())
    }

    fn part(&self, held: &Type, step: &AccessStep<usize>) -> Option<Type> {
        match step.field() {
            Some((_, label)) => self.types.fields().field_of(held, label),
            None => match held.referent() {
                Type::Named(_, parts) => parts.get(step.type_part()?).cloned(),
                _ => None,
            },
        }
    }
}
