use super::access::Access;
use super::representation::Representation;
use super::scheme_position::SchemePosition;
use super::text_position::TextPositions;
use super::type_path::TypePath;
use crate::core::PrimitiveType;
use crate::types::{GenericId, Type};

pub struct SchemePositions {
    found: Vec<SchemePosition>,
    path: TypePath,
}

impl SchemePositions {
    pub fn of(declared: &Type, instantiated: &Type) -> Vec<SchemePosition> {
        let mut positions = Self {
            found: Vec::new(),
            path: TypePath::default(),
        };
        positions.visit(declared, instantiated, Access::Direct);
        positions.found
    }

    fn visit(&mut self, declared: &Type, instantiated: &Type, access: Access) {
        match (declared, instantiated) {
            (Type::Generic(generic), _) => self.visit_generic(*generic, instantiated, access),
            (Type::Ref(_, inner) | Type::Mut(_, inner), _) => self.visit(
                inner,
                Self::referent(instantiated),
                Self::access_behind(declared),
            ),
            (_, Type::Ref(_, inner) | Type::Mut(_, inner)) => self.visit(declared, inner, access),
            (Type::Primitive(primitive), _) => self.visit_written(*primitive, access),
            (Type::Named(_, declared_parts), Type::Named(_, parts)) => {
                self.visit_parts(declared_parts, parts)
            }
            (
                Type::Function(_, declared_parameters, declared_result),
                Type::Function(_, parameters, result),
            ) => {
                self.visit_parts(declared_parameters, parameters);
                self.visit_part(TypePath::RESULT, (declared_result, result));
            }
            _ => {}
        }
    }

    fn visit_parts(&mut self, declared: &[Type], instantiated: &[Type]) {
        for (part, pair) in declared.iter().zip(instantiated).enumerate() {
            self.visit_part(part, pair);
        }
    }

    fn visit_part(&mut self, part: usize, (declared, instantiated): (&Type, &Type)) {
        self.path.enter(part);
        self.visit(declared, instantiated, Access::Direct);
        self.path.leave();
    }

    fn access_behind(reference: &Type) -> Access {
        match reference {
            Type::Mut(..) => Access::Mutable,
            _ => Access::Referenced,
        }
    }

    fn referent(ty: &Type) -> &Type {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => inner,
            other => other,
        }
    }

    fn visit_generic(&mut self, generic: GenericId, instantiated: &Type, access: Access) {
        for position in TextPositions::of(instantiated) {
            self.found.push(SchemePosition::Generic {
                generic,
                outer: self.path.clone(),
                inner: position.path,
                access,
            });
        }
    }

    fn visit_written(&mut self, primitive: PrimitiveType, access: Access) {
        if let Some(written) = Representation::written(primitive, access) {
            self.found.push(SchemePosition::Written {
                path: self.path.clone(),
                written,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Access, SchemePosition, SchemePositions, TypePath};
    use crate::core::{BindingId, PrimitiveType};
    use crate::ownership::text::representation::Representation;
    use crate::types::{GenericId, Type};

    struct Types;

    impl Types {
        fn vec_of(item: Type) -> Type {
            Type::Named(BindingId::from_index(7), vec![item])
        }

        fn text() -> Type {
            Type::Primitive(PrimitiveType::String)
        }
    }

    #[test]
    fn a_generic_element_matches_the_text_it_was_given() {
        let generic = GenericId::new(0);
        let positions = SchemePositions::of(
            &Type::mutable(Types::vec_of(Type::Generic(generic))),
            &Types::vec_of(Types::text()),
        );
        assert_eq!(
            positions,
            vec![SchemePosition::Generic {
                generic,
                outer: TypePath::default().child(0),
                inner: TypePath::default(),
                access: Access::Direct,
            }]
        );
    }

    #[test]
    fn a_generic_behind_a_shared_reference_is_referenced() {
        let generic = GenericId::new(0);
        let positions = SchemePositions::of(
            &Type::shared(Type::Generic(generic)),
            &Type::shared(Types::text()),
        );
        assert!(matches!(
            positions[0],
            SchemePosition::Generic {
                access: Access::Referenced,
                ..
            }
        ));
        assert!(positions[0].path().is_top());
    }

    #[test]
    fn a_written_string_behind_a_reference_is_lent() {
        let positions = SchemePositions::of(&Type::shared(Types::text()), &Types::text());
        assert_eq!(
            positions,
            vec![SchemePosition::Written {
                path: TypePath::default(),
                written: Representation::Lent,
            }]
        );
    }

    #[test]
    fn a_written_mutable_string_is_mutable() {
        let positions = SchemePositions::of(&Type::mutable(Types::text()), &Types::text());
        assert_eq!(
            positions,
            vec![SchemePosition::Written {
                path: TypePath::default(),
                written: Representation::Mutable,
            }]
        );
    }

    #[test]
    fn a_written_string_is_owned() {
        let positions = SchemePositions::of(&Types::text(), &Type::shared(Types::text()));
        assert!(matches!(
            positions[0],
            SchemePosition::Written {
                written: Representation::Owned,
                ..
            }
        ));
    }

    #[test]
    fn a_generic_path_runs_through_its_outer_and_inner_parts() {
        let generic = GenericId::new(0);
        let pair = Type::Named(BindingId::from_index(8), vec![Types::text()]);
        let positions =
            SchemePositions::of(&Types::vec_of(Type::Generic(generic)), &Types::vec_of(pair));
        assert_eq!(positions[0].path(), TypePath::default().child(0).child(0));
    }

    #[test]
    fn a_written_path_is_its_own_place() {
        let positions =
            SchemePositions::of(&Types::vec_of(Types::text()), &Types::vec_of(Types::text()));
        assert_eq!(positions[0].path(), TypePath::default().child(0));
    }

    #[test]
    fn a_function_type_reaches_the_generics_of_its_parameters_and_result() {
        let generic = GenericId::new(0);
        let function = |parameter: Type, result: Type| {
            Type::Function(
                crate::core::ClosureKind::Fn,
                vec![parameter],
                Box::new(result),
            )
        };
        let positions = SchemePositions::of(
            &function(Type::shared(Type::Generic(generic)), Type::Generic(generic)),
            &function(Type::shared(Types::text()), Types::text()),
        );
        assert!(matches!(
            &positions[..],
            [
                SchemePosition::Generic {
                    access: Access::Referenced,
                    ..
                },
                SchemePosition::Generic {
                    access: Access::Direct,
                    ..
                }
            ]
        ));
        assert_eq!(positions[1].path(), TypePath::default().result());
    }

    #[test]
    fn a_reference_declared_over_a_value_still_reaches_its_generic() {
        let generic = GenericId::new(0);
        let positions = SchemePositions::of(&Type::shared(Type::Generic(generic)), &Types::text());
        assert!(matches!(
            positions.as_slice(),
            [SchemePosition::Generic {
                access: Access::Referenced,
                ..
            }]
        ));
    }

    #[test]
    fn a_declared_part_that_its_instantiation_does_not_match_holds_no_position() {
        let declared = Types::vec_of(Types::text());
        let positions = SchemePositions::of(&declared, &Type::Generic(GenericId::new(0)));
        assert!(positions.is_empty());
    }
}
