use super::typed::{TypedArgument, TypedAssignment, TypedExpr};
use crate::types::fields::AccessPath;

impl TypedAssignment {
    pub const PLACE_POSITION: usize = 0;

    pub fn key_positions<K>(path: &AccessPath<K>) -> AccessPath<usize> {
        let mut position = Self::PLACE_POSITION;
        path.map_keys(|_| {
            position += 1;
            position
        })
    }

    pub fn new(
        path: AccessPath<usize>,
        template: TypedExpr,
        arguments: Vec<TypedArgument>,
    ) -> Self {
        Self {
            path,
            template,
            arguments,
        }
    }

    pub fn place(&self) -> &TypedArgument {
        &self.arguments[Self::PLACE_POSITION]
    }

    pub fn value(&self) -> &TypedArgument {
        &self.arguments[self.value_position()]
    }

    pub fn keys(&self) -> &[TypedArgument] {
        &self.arguments[Self::PLACE_POSITION + 1..self.value_position()]
    }

    pub fn keyed_path(&self) -> AccessPath<&TypedArgument> {
        self.path.map_keys(|position| &self.arguments[*position])
    }

    pub fn value_position(&self) -> usize {
        self.arguments.len() - 1
    }
}

#[cfg(test)]
mod tests {
    use crate::core::Literal;
    use crate::source::{SourceId, Span};
    use crate::types::ClosureKind;
    use crate::types::fields::{AccessPath, AccessStep};
    use crate::types::rust_leaf::RustLeaf;
    use crate::types::ty::Type;
    use crate::types::typed::TypedAssignment;
    use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

    struct WriteFixture;

    impl WriteFixture {
        const TEMPLATE: &'static str = "{0}[{index 1}] = {2}";

        fn assignment(path: AccessPath<usize>) -> TypedAssignment {
            let signature = Type::Function(ClosureKind::Fn, Vec::new(), Box::new(Type::unit()));
            let template = RustLeaf::new(Self::TEMPLATE).typed(signature, Self::span(0));
            let arguments = (0..3).map(Self::argument).collect();
            TypedAssignment::new(path, template, arguments)
        }

        fn argument(position: usize) -> TypedArgument {
            TypedArgument {
                value: TypedExpr {
                    kind: TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Bool(true))),
                    ty: Type::bool(),
                    span: Self::span(position),
                },
                borrow: Borrow::Mutable,
            }
        }

        fn span(position: usize) -> Span {
            Span::new(SourceId::new(0), position..position + 1)
        }

        fn starts(arguments: &[TypedArgument]) -> Vec<usize> {
            (arguments.iter())
                .map(|argument| argument.value.span.range().start)
                .collect()
        }
    }

    #[test]
    fn an_assignment_keeps_its_path_and_template() {
        let assignment = WriteFixture::assignment(AccessPath::new(vec![AccessStep::MapKey(1)]));
        let TypedExprKind::Leaf(TypedLeaf::Rust(template)) = &assignment.template.kind else {
            panic!("the template is a Rust leaf");
        };
        assert_eq!(&*template.template, WriteFixture::TEMPLATE);
        assert!(matches!(assignment.path.steps(), [AccessStep::MapKey(1)]));
    }

    #[test]
    fn the_keys_of_a_path_stand_after_the_place() {
        let path = AccessPath::new(vec![AccessStep::Index("first"), AccessStep::MapKey("last")]);
        let positions = TypedAssignment::key_positions(&path);
        assert_eq!(positions.keys().collect::<Vec<_>>(), [&1, &2]);
    }

    #[test]
    fn an_assignment_names_its_place_and_keys() {
        let assignment = WriteFixture::assignment(AccessPath::new(vec![AccessStep::Index(1)]));
        assert_eq!(assignment.place().value.span.range().start, 0);
        assert_eq!(WriteFixture::starts(assignment.keys()), [1]);
    }
}
