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

#[cfg(test)]
mod tests {
    use super::AssignmentRetyping;
    use crate::ownership::text::text_types::TextTypes;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::{TypedAssignment, TypedExpr, TypedExprKind};

    struct WrittenAssignment;

    impl WrittenAssignment {
        fn viewed_queries(place: &str) -> usize {
            let fixture = TypedProgramFixture::new(&format!(
                "(defstruct tally :counts (hash-map (ref str) int))
                 (defn main ()
                   (local all (vec (->tally (hash-map \"a\" 1))))
                   (local rows (vec (hash-map \"a\" 1)))
                   (set! {place} 2))"
            ));
            let assignment = Self::first_in(fixture.definition_value("main"))
                .expect("the function assigns a value");
            AssignmentRetyping::new(TextTypes::new(fixture.program()))
                .viewed_queries(assignment)
                .len()
        }

        fn first_in(expr: &TypedExpr) -> Option<&TypedAssignment> {
            match &expr.kind {
                TypedExprKind::Assign(assignment) => Some(assignment),
                _ => expr.children().into_iter().find_map(Self::first_in),
            }
        }
    }

    #[test]
    fn a_key_of_a_map_of_views_is_viewed_through_a_field_and_an_element() {
        assert_eq!(
            WrittenAssignment::viewed_queries("(at (:counts (at all 0)) \"a\")"),
            1
        );
        assert_eq!(
            WrittenAssignment::viewed_queries("(at (at rows 0) \"a\")"),
            1
        );
    }
}
