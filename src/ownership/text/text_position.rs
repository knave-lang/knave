use super::access::Access;
use super::representation::Representation;
use super::type_path::TypePath;
use crate::core::PrimitiveType;
use crate::types::Type;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextPosition {
    pub path: TypePath,
    pub written: Representation,
}

impl TextPosition {
    pub fn is_written_reference(&self) -> bool {
        matches!(self.written, Representation::View | Representation::Lent)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FunctionParts {
    Visited,
    Skipped,
}

pub struct TextPositions {
    found: Vec<TextPosition>,
    functions: FunctionParts,
    path: TypePath,
}

impl TextPositions {
    pub fn of(ty: &Type) -> Vec<TextPosition> {
        Self::visited(ty, FunctionParts::Visited)
    }

    pub fn elements(ty: &Type) -> Vec<TypePath> {
        Self::visited(ty, FunctionParts::Skipped)
            .into_iter()
            .map(|position| position.path)
            .filter(|path| !path.is_top())
            .collect()
    }

    fn visited(ty: &Type, functions: FunctionParts) -> Vec<TextPosition> {
        if !Self::holds_text(ty) {
            return Vec::new();
        }
        let mut positions = Self {
            found: Vec::new(),
            functions,
            path: TypePath::default(),
        };
        positions.visit(ty, Access::Direct);
        positions.found
    }

    pub fn holds_text(ty: &Type) -> bool {
        match ty {
            Type::Primitive(primitive) => Self::is_text(*primitive),
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::holds_text(inner),
            Type::Named(_, parts) => parts.iter().any(Self::holds_text),
            Type::Function(_, parameters, result) => {
                parameters.iter().any(Self::holds_text) || Self::holds_text(result)
            }
            Type::Var(_) | Type::Generic(_) | Type::TraitObject(_) => false,
        }
    }

    pub fn holds_top_text(ty: &Type) -> bool {
        match ty {
            Type::Primitive(primitive) => Self::is_text(*primitive),
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::holds_top_text(inner),
            _ => false,
        }
    }

    fn is_text(primitive: PrimitiveType) -> bool {
        Representation::written(primitive, Access::Direct).is_some()
    }

    fn visit(&mut self, ty: &Type, access: Access) {
        match ty {
            Type::Primitive(primitive) => self.visit_primitive(*primitive, access),
            Type::Ref(_, inner) => self.visit(inner, Access::Referenced),
            Type::Mut(_, inner) => self.visit(inner, Access::Mutable),
            Type::Named(_, arguments) => self.visit_parts(arguments),
            Type::Function(..) if self.functions == FunctionParts::Skipped => {}
            Type::Function(_, parameters, result) => {
                self.visit_parts(parameters);
                self.visit_part(TypePath::RESULT, result);
            }
            Type::Var(_) | Type::Generic(_) | Type::TraitObject(_) => {}
        }
    }

    fn visit_parts(&mut self, parts: &[Type]) {
        for (part, ty) in parts.iter().enumerate() {
            self.visit_part(part, ty);
        }
    }

    fn visit_part(&mut self, part: usize, ty: &Type) {
        self.path.enter(part);
        self.visit(ty, Access::Direct);
        self.path.leave();
    }

    fn visit_primitive(&mut self, primitive: PrimitiveType, access: Access) {
        if let Some(written) = Representation::written(primitive, access) {
            let path = self.path.clone();
            self.found.push(TextPosition { path, written });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Representation, TextPositions, TypePath};
    use crate::core::PrimitiveType;
    use crate::types::Type;

    struct Types;

    impl Types {
        fn text(primitive: PrimitiveType) -> Type {
            Type::Primitive(primitive)
        }
    }

    #[test]
    fn a_shared_string_at_the_top_is_lent_text() {
        let positions = TextPositions::of(&Type::shared(Types::text(PrimitiveType::String)));
        assert_eq!(positions[0].written, Representation::Lent);
        assert!(positions[0].path.is_top());
    }

    #[test]
    fn a_mutable_string_is_mutable_text() {
        let positions = TextPositions::of(&Type::mutable(Types::text(PrimitiveType::String)));
        assert_eq!(positions[0].written, Representation::Mutable);
    }

    #[test]
    fn a_string_at_the_top_is_owned_text() {
        let positions = TextPositions::of(&Types::text(PrimitiveType::String));
        assert_eq!(positions[0].written, Representation::Owned);
    }

    #[test]
    fn a_reference_to_a_string_inside_a_type_is_lent() {
        let option = Type::Named(
            crate::core::BindingId::from_index(0),
            vec![Type::shared(Types::text(PrimitiveType::String))],
        );
        let positions = TextPositions::of(&option);
        assert_eq!(positions[0].written, Representation::Lent);
        assert_eq!(positions[0].path, TypePath::default().child(0));
    }

    #[test]
    fn views_and_lent_text_are_written_references() {
        let lent = TextPositions::of(&Type::shared(Types::text(PrimitiveType::String)));
        let view = TextPositions::of(&Type::str_ref());
        let owned = TextPositions::of(&Types::text(PrimitiveType::String));
        assert!(lent[0].is_written_reference());
        assert!(view[0].is_written_reference());
        assert!(!owned[0].is_written_reference());
    }

    #[test]
    fn unsized_text_inside_a_type_is_owned() {
        let boxed = Type::Named(
            crate::core::BindingId::from_index(0),
            vec![Types::text(PrimitiveType::Str)],
        );
        assert_eq!(TextPositions::of(&boxed)[0].written, Representation::Owned);
    }

    #[test]
    fn the_elements_of_a_type_leave_out_its_top_and_its_functions() {
        let function = Type::Function(
            crate::core::ClosureKind::Fn,
            vec![Type::str_ref()],
            Box::new(Type::unit()),
        );
        let pair = Type::Named(
            crate::core::BindingId::from_index(0),
            vec![Type::str_ref(), function],
        );
        assert_eq!(
            TextPositions::elements(&pair),
            vec![TypePath::default().child(0)]
        );
        assert!(TextPositions::elements(&Type::str_ref()).is_empty());
    }

    #[test]
    fn a_vector_of_text_holds_no_text_at_its_top() {
        let names = Type::Named(crate::core::BindingId::from_index(0), vec![Type::str_ref()]);
        assert!(TextPositions::holds_text(&names));
        assert!(!TextPositions::holds_top_text(&names));
        assert!(TextPositions::holds_top_text(&Type::str_ref()));
    }

    #[test]
    fn a_function_type_holds_text_at_its_parameters_and_result() {
        let function = Type::Function(
            crate::core::ClosureKind::Fn,
            vec![Type::unit(), Type::str_ref()],
            Box::new(Types::text(PrimitiveType::String)),
        );
        let paths: Vec<TypePath> = TextPositions::of(&function)
            .into_iter()
            .map(|position| position.path)
            .collect();
        assert_eq!(
            paths,
            vec![TypePath::default().child(1), TypePath::default().result()]
        );
        assert!(!TextPositions::holds_top_text(&function));
    }

    #[test]
    fn a_function_holds_text_through_a_parameter_or_its_result() {
        let returning = Type::Function(
            crate::core::ClosureKind::Fn,
            vec![Type::unit()],
            Box::new(Types::text(PrimitiveType::String)),
        );
        let taking = Type::Function(
            crate::core::ClosureKind::Fn,
            vec![Type::str_ref()],
            Box::new(Type::unit()),
        );
        let neither = Type::Function(crate::core::ClosureKind::Fn, vec![], Box::new(Type::unit()));
        assert!(TextPositions::holds_text(&returning));
        assert!(TextPositions::holds_text(&taking));
        assert!(!TextPositions::holds_text(&neither));
    }

    #[test]
    fn mutable_text_is_top_text_and_unit_holds_none() {
        let mutable = Type::mutable(Types::text(PrimitiveType::String));
        assert!(TextPositions::holds_top_text(&mutable));
        assert!(TextPositions::holds_text(&mutable));
        assert!(!TextPositions::holds_text(&Type::unit()));
    }

    #[test]
    fn a_generic_part_beside_text_holds_no_position() {
        let pair = Type::Named(
            crate::core::BindingId::from_index(0),
            vec![
                Type::Generic(crate::types::GenericId::new(0)),
                Type::str_ref(),
            ],
        );
        let paths: Vec<TypePath> = TextPositions::of(&pair)
            .into_iter()
            .map(|position| position.path)
            .collect();
        assert_eq!(paths, vec![TypePath::default().child(1)]);
    }
}
