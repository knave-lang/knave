use crate::core::PairPosition;
use crate::ownership::text::source::Source;
use crate::ownership::text::text_value::TextValue;
use crate::ownership::text::transfer::Transfer;
use crate::ownership::text::type_path::{PathParts, TypePath};
use crate::ownership::text::value_parts::ValueParts;
use crate::source::Span;
use crate::types::{GenericParam, Type};

#[derive(Clone, Default)]
pub struct FieldArguments {
    parts: Vec<(TypePath, usize)>,
}

impl FieldArguments {
    pub fn of(params: &[GenericParam], field: &Type) -> Self {
        let mut arguments = Self::default();
        arguments.find(params, field, &TypePath::default());
        arguments
    }

    pub fn of_part(part: PairPosition) -> Self {
        Self {
            parts: vec![(TypePath::default(), part.index())],
        }
    }

    fn find(&mut self, params: &[GenericParam], ty: &Type, path: &TypePath) {
        match ty {
            Type::Generic(generic) => {
                let argument = (params.iter()).position(|param| param.id == *generic);
                self.parts
                    .extend(argument.map(|argument| (path.clone(), argument)));
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.find(params, inner, path),
            Type::Named(_, parts) => self.find_in_parts(params, parts, path),
            Type::Function(_, parameters, result) => {
                self.find_in_parts(params, parameters, path);
                self.find(params, result, &path.result());
            }
            _ => {}
        }
    }

    fn find_in_parts(&mut self, params: &[GenericParam], parts: &[Type], path: &TypePath) {
        for (part, ty) in parts.iter().enumerate() {
            self.find(params, ty, &path.child(part));
        }
    }

    pub fn whole(&self) -> Option<usize> {
        (self.parts.iter())
            .find(|(path, _)| path.is_top())
            .map(|(_, argument)| *argument)
    }

    pub fn kept_by_the_field(&self, read: &TextValue) -> TextValue {
        let kept = match self.argument_path(&TypePath::default()) {
            Some(_) => TextValue::default(),
            None => ValueParts::of(read).top(),
        };
        (read.nested().iter())
            .filter(|(path, _)| self.argument_path(path).is_none())
            .fold(kept, |kept, (path, node)| kept.nesting(path.clone(), *node))
    }

    pub fn read(&self, structure: &TextValue, (span, transfer): (Span, Transfer)) -> TextValue {
        (self.parts.iter())
            .flat_map(|(outer, argument)| {
                (structure.nested().iter()).filter_map(move |(path, node)| {
                    Some((outer.joined(&path.below(*argument)?), *node))
                })
            })
            .fold(TextValue::default(), |read, (path, node)| {
                if path.is_top() {
                    let text = TextValue::from(Source::Slot(node), span);
                    read.merged(text.transferred(transfer))
                } else {
                    read.nesting(path, node)
                }
            })
    }

    pub fn argument_path(&self, path: &TypePath) -> Option<TypePath> {
        self.parts.iter().find_map(|(outer, argument)| {
            let inner = PathParts::of(path).after(outer)?;
            Some(TypePath::default().child(*argument).joined(&inner))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::FieldArguments;
    use crate::ownership::text::flow_fixture::FlowFixture;
    use crate::ownership::text::node_id::NodeId;
    use crate::ownership::text::source::Source;
    use crate::ownership::text::text_value::TextValue;
    use crate::ownership::text::type_path::TypePath;
    use crate::types::{ClosureKind, GenericId, GenericParam, Type};

    struct HolderFixture;

    impl HolderFixture {
        fn item() -> GenericId {
            GenericId::new(0)
        }

        fn arguments(field: &Type) -> FieldArguments {
            let item = GenericParam {
                id: Self::item(),
                name: "T".into(),
                bounds: Vec::new(),
            };
            FieldArguments::of(&[item], field)
        }

        fn text() -> TextValue {
            TextValue::from(Source::Slot(NodeId(0)), FlowFixture::span(1))
        }
    }

    #[test]
    fn the_result_of_a_function_field_is_read_from_the_argument() {
        let item = Type::Generic(HolderFixture::item());
        let maker = Type::Function(ClosureKind::Fn, Vec::new(), Box::new(item));
        let arguments = HolderFixture::arguments(&maker);
        assert!(
            arguments
                .argument_path(&TypePath::default().result())
                .is_some()
        );
    }

    #[test]
    fn a_field_of_the_argument_type_keeps_no_text_of_its_own() {
        let arguments = HolderFixture::arguments(&Type::Generic(HolderFixture::item()));
        let kept = arguments.kept_by_the_field(&HolderFixture::text());
        assert!(kept.sources().is_empty());
    }

    #[test]
    fn a_text_field_keeps_its_text() {
        let arguments = HolderFixture::arguments(&Type::str_ref());
        let kept = arguments.kept_by_the_field(&HolderFixture::text());
        assert_eq!(kept.sources().len(), 1);
    }
}
