use crate::ownership::text::fields::field_arguments::FieldArguments;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::text_value::TextValue;
use crate::ownership::text::type_path::TypePath;
use crate::ownership::text::value_parts::ValueParts;
use crate::ownership::text::walk_context::WalkContext;

pub struct FieldPlacement<'a> {
    arguments: &'a FieldArguments,
}

impl<'a> FieldPlacement<'a> {
    pub fn new(arguments: &'a FieldArguments) -> Self {
        Self { arguments }
    }

    pub fn place(
        &self,
        context: &mut WalkContext<'_, '_>,
        (structure, value): (&Slot, &TextValue),
    ) -> TextValue {
        let top = ValueParts::of(value).top();
        let kept = match self.arguments.argument_path(&TypePath::default()) {
            Some(path) => {
                context.receive(&structure.nested(&path), &top);
                TextValue::default()
            }
            None => top,
        };
        (value.nested().iter()).fold(kept, |kept, (path, node)| {
            match self.arguments.argument_path(path) {
                Some(argument) => {
                    let placed = context.nodes().node(structure.nested(&argument));
                    context.nodes().unite(placed, *node);
                    kept
                }
                None => kept.nesting(path.clone(), *node),
            }
        })
    }
}
