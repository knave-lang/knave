use std::convert::Infallible;
use std::ops::ControlFlow;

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

pub struct TextPositions;

impl TextPositions {
    pub fn of(ty: &Type) -> Vec<TextPosition> {
        Self::visited(ty, FunctionParts::Visited)
    }

    pub fn written_out(ty: &Type) -> Vec<TextPosition> {
        let bare = Self::bare(ty);
        Self::of(ty)
            .into_iter()
            .filter(|position| !bare.contains(&position.path))
            .collect()
    }

    fn bare(ty: &Type) -> Vec<TypePath> {
        let mut found = Vec::new();
        Self::add_bare(ty, &TypePath::default(), &mut found);
        found
    }

    fn add_bare(ty: &Type, path: &TypePath, found: &mut Vec<TypePath>) {
        match ty {
            _ if Self::is_bare(ty) => found.push(path.clone()),
            Type::Ref(_, inner) | Type::Mut(_, inner) if !Self::is_bare(inner) => {
                Self::add_bare(inner, path, found)
            }
            Type::Named(_, parts) => Self::add_bare_parts(parts, path, found),
            Type::Function(_, parameters, result) => {
                Self::add_bare_parts(parameters, path, found);
                Self::add_bare(result, &path.result(), found);
            }
            _ => {}
        }
    }

    fn is_bare(ty: &Type) -> bool {
        matches!(ty, Type::Primitive(PrimitiveType::Str))
    }

    fn add_bare_parts(parts: &[Type], path: &TypePath, found: &mut Vec<TypePath>) {
        for (part, ty) in parts.iter().enumerate() {
            Self::add_bare(ty, &path.child(part), found);
        }
    }

    pub fn elements(ty: &Type) -> Vec<TypePath> {
        Self::visited(ty, FunctionParts::Skipped)
            .into_iter()
            .map(|position| position.path)
            .filter(|path| !path.is_top())
            .collect()
    }

    pub fn holds_text(ty: &Type) -> bool {
        TypeText::new(FunctionParts::Visited, |_: &PartTrail<'_>, _| {
            ControlFlow::Break(())
        })
        .walk(ty)
        .is_break()
    }

    pub fn holds_top_text(ty: &Type) -> bool {
        TypeText::new(FunctionParts::Visited, |trail: &PartTrail<'_>, _| {
            ControlFlow::Break(trail.is_top())
        })
        .walk(ty)
        .break_value()
        .unwrap_or(false)
    }

    pub fn is_owned_text(ty: &Type) -> bool {
        matches!(Self::of(ty).as_slice(), [position] if position.path.is_top() && position.written == Representation::Owned)
    }

    fn visited(ty: &Type, functions: FunctionParts) -> Vec<TextPosition> {
        let mut positions = Vec::new();
        let ControlFlow::Continue(()) =
            TypeText::new(functions, |trail: &PartTrail<'_>, written| {
                positions.push(TextPosition {
                    path: trail.path(),
                    written,
                });
                ControlFlow::<Infallible>::Continue(())
            })
            .walk(ty);
        positions
    }
}

struct TypeText<F> {
    functions: FunctionParts,
    found: F,
}

impl<B, F: FnMut(&PartTrail<'_>, Representation) -> ControlFlow<B>> TypeText<F> {
    fn new(functions: FunctionParts, found: F) -> Self {
        Self { functions, found }
    }

    fn walk(mut self, ty: &Type) -> ControlFlow<B> {
        self.visit(ty, Access::Direct, &PartTrail::TOP)
    }

    fn visit(&mut self, ty: &Type, access: Access, trail: &PartTrail<'_>) -> ControlFlow<B> {
        match ty {
            Type::Primitive(primitive) => self.visit_primitive(*primitive, access, trail),
            Type::Ref(_, inner) => self.visit(inner, Access::Referenced, trail),
            Type::Mut(_, inner) => self.visit(inner, Access::Mutable, trail),
            Type::Named(_, arguments) => self.visit_parts(arguments, trail),
            Type::Function(_, parameters, result) => {
                self.visit_function((parameters, result), trail)
            }
            Type::Var(_) | Type::Generic(_) | Type::TraitObject(_) => ControlFlow::Continue(()),
        }
    }

    fn visit_function(
        &mut self,
        (parameters, result): (&[Type], &Type),
        trail: &PartTrail<'_>,
    ) -> ControlFlow<B> {
        if self.functions == FunctionParts::Skipped {
            return ControlFlow::Continue(());
        }
        self.visit_parts(parameters, trail)?;
        self.visit(result, Access::Direct, &trail.then(TypePath::RESULT))
    }

    fn visit_parts(&mut self, parts: &[Type], trail: &PartTrail<'_>) -> ControlFlow<B> {
        for (part, ty) in parts.iter().enumerate() {
            self.visit(ty, Access::Direct, &trail.then(part))?;
        }
        ControlFlow::Continue(())
    }

    fn visit_primitive(
        &mut self,
        primitive: PrimitiveType,
        access: Access,
        trail: &PartTrail<'_>,
    ) -> ControlFlow<B> {
        match Representation::written(primitive, access) {
            Some(written) => (self.found)(trail, written),
            None => ControlFlow::Continue(()),
        }
    }
}

struct PartTrail<'t> {
    last: Option<(usize, &'t PartTrail<'t>)>,
}

impl<'t> PartTrail<'t> {
    const TOP: PartTrail<'static> = PartTrail { last: None };

    fn then(&'t self, part: usize) -> Self {
        Self {
            last: Some((part, self)),
        }
    }

    fn is_top(&self) -> bool {
        self.last.is_none()
    }

    fn path(&self) -> TypePath {
        let mut parts = Vec::new();
        let mut trail = self;
        while let Some((part, outer)) = trail.last {
            parts.push(part);
            trail = outer;
        }
        parts.reverse();
        TypePath::from(parts)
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

    #[test]
    fn a_nested_text_position_runs_outer_parts_first() {
        let inner = Type::Named(
            crate::core::BindingId::from_index(0),
            vec![Type::unit(), Type::str_ref()],
        );
        let outer = Type::Named(crate::core::BindingId::from_index(1), vec![inner]);
        let positions = TextPositions::of(&outer);
        assert_eq!(positions[0].path, TypePath::default().child(0).child(1));
        assert!(!TextPositions::holds_top_text(&outer));
    }

    #[test]
    fn unsized_text_inside_a_function_type_is_no_written_position() {
        let function = Type::Function(
            crate::core::ClosureKind::Fn,
            vec![Types::text(PrimitiveType::Str), Type::str_ref()],
            Box::new(Types::text(PrimitiveType::Str)),
        );
        let paths: Vec<TypePath> = TextPositions::written_out(&function)
            .into_iter()
            .map(|position| position.path)
            .collect();
        assert_eq!(paths, vec![TypePath::default().child(1)]);
    }
}
