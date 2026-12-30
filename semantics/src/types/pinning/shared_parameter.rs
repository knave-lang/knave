use rustc_hash::FxHashMap;

use crate::types::fields::FieldPlace;
use crate::types::structs::StructDefinition;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedArgument, TypedExpr};

pub(super) struct SharedParameter {
    generic: GenericId,
    declared: Vec<Type>,
    takes_a_lent_function_beside_another: bool,
}

impl SharedParameter {
    pub(super) fn among(declared: &[Type], generic: GenericId) -> Option<Self> {
        let is_whole_type = declared.contains(&Type::Generic(generic));
        let types: Vec<&Type> = declared.iter().collect();
        (is_whole_type && StructDefinition::is_shared(generic, &types)).then(|| Self {
            generic,
            declared: declared.to_vec(),
            takes_a_lent_function_beside_another: false,
        })
    }

    pub(super) fn is(&self, generic: GenericId) -> bool {
        self.generic == generic
    }

    pub(super) fn is_refused(&self, agreed: &FxHashMap<GenericId, Type>) -> bool {
        self.takes_a_lent_function_beside_another
            && matches!(agreed.get(&self.generic), Some(Type::Function(..)))
    }

    pub(super) fn record_call(&mut self, arguments: &[TypedArgument]) {
        self.takes_a_lent_function_beside_another |=
            self.takes_a_lent_value(arguments) && !self.takes_one_place(arguments);
    }

    fn takes_a_lent_value(&self, arguments: &[TypedArgument]) -> bool {
        self.given(arguments)
            .any(|(declared, value)| value.ty.is_reference() && !declared.is_reference())
    }

    fn takes_one_place(&self, arguments: &[TypedArgument]) -> bool {
        let mut places = self.given(arguments).map(|(_, value)| value.field_place());
        let Some(Some(first)) = places.next() else {
            return false;
        };
        places.all(|place| place.is_some_and(|place| Self::is_same_place(&first, &place)))
    }

    fn is_same_place(left: &FieldPlace<'_>, right: &FieldPlace<'_>) -> bool {
        left.root == right.root && left.names().eq(right.names())
    }

    fn given<'g>(
        &'g self,
        arguments: &'g [TypedArgument],
    ) -> impl Iterator<Item = (&'g Type, &'g TypedExpr)> {
        (self.declared.iter().zip(arguments))
            .filter(|(declared, _)| declared.mentions(self.generic))
            .map(|(declared, argument)| (declared, &argument.value))
    }
}

#[cfg(test)]
mod tests {
    use crate::typed_fixtures::TypedSource;
    use crate::types::DefinitionGraph;
    use crate::types::pinning::{InstantiationReport, Pinning};

    struct ConstructorCalls {
        source: TypedSource,
    }

    impl ConstructorCalls {
        const DEFINITIONS: &str = "
            (defstruct (solo a) :item a)
            (defstruct (rack a) :top (solo a) :bottom (solo a))
            (defstruct (duo a) :first a :last a)
            (defstruct (sized a) :first a :last a :size int)
            (defstruct (lent a) :own a :also a :seen (ref a))
            (defn seven () (the int 7))
            (defn eight () (the int 8))
            (def chosen (if (> (len (vec 1)) 0) seven eight))";

        fn in_main(body: &str) -> Self {
            let source = format!("{}\n(defn main () {body})", Self::DEFINITIONS);
            Self {
                source: TypedSource::expand(&source),
            }
        }

        fn stays_generic(&self, constructor: &str) -> bool {
            let program = self.source.program();
            let graph = DefinitionGraph::of(program);
            let report = InstantiationReport::of(program, &graph, &self.source.check(&graph));
            let pinning = Pinning::of(&report);
            !pinning.pins()[&self.source.binding_named(constructor)].is_concrete()
        }
    }

    #[test]
    fn a_constructor_of_two_functions_stays_generic() {
        let calls = ConstructorCalls::in_main("(->duo seven eight)");
        assert!(calls.stays_generic("make-duo"));
    }

    #[test]
    fn a_field_read_beside_another_function_pins_the_constructor() {
        let calls = ConstructorCalls::in_main(
            "(let (kept (->solo seven)) (println (len (vec (->duo (:item kept) eight)))))",
        );
        assert!(!calls.stays_generic("make-duo"));
    }

    #[test]
    fn a_later_call_of_two_functions_leaves_the_constructor_pinned() {
        let calls = ConstructorCalls::in_main(
            "(let (kept (->solo seven))
               (println (len (vec (->duo (:item kept) eight))))
               (println (len (vec (->duo seven eight)))))",
        );
        assert!(!calls.stays_generic("make-duo"));
    }

    #[test]
    fn one_field_read_twice_beside_a_number_leaves_the_constructor_generic() {
        let calls = ConstructorCalls::in_main(
            "(let (kept (->solo seven))
               (println (:size (->sized (:item kept) (:item kept) 1))))",
        );
        assert!(calls.stays_generic("make-sized"));
    }

    #[test]
    fn one_field_of_two_locals_pins_the_constructor() {
        let calls = ConstructorCalls::in_main(
            "(let (kept (->solo seven) spare (->solo eight))
               (println (len (vec (->duo (:item kept) (:item spare))))))",
        );
        assert!(!calls.stays_generic("make-duo"));
    }

    #[test]
    fn two_fields_of_one_local_pin_the_constructor() {
        let calls = ConstructorCalls::in_main(
            "(let (kept (->rack (->solo seven) (->solo eight)))
               (println (len (vec (->duo (:item (:top kept)) (:item (:bottom kept)))))))",
        );
        assert!(!calls.stays_generic("make-duo"));
    }

    #[test]
    fn a_field_read_twice_from_values_without_a_name_pins_the_constructor() {
        let calls = ConstructorCalls::in_main(
            "(println (len (vec (->duo (:item (->solo seven)) (:item (->solo seven))))))",
        );
        assert!(!calls.stays_generic("make-duo"));
    }

    #[test]
    fn a_reference_in_a_field_that_declares_one_leaves_the_constructor_generic() {
        let calls = ConstructorCalls::in_main(
            "(match (->lent chosen eight (ref chosen))
               ((lent :own own :also _ :seen _) (println (own))))",
        );
        assert!(calls.stays_generic("make-lent"));
    }

    #[test]
    fn a_refused_call_pins_every_constructor() {
        let calls = ConstructorCalls::in_main(
            "(let (kept (->solo seven))
               (println (len (vec (->duo (:item kept) eight))))
               (println (:size (->sized seven eight 1))))",
        );
        assert!(!calls.stays_generic("make-sized"));
    }

    #[test]
    fn a_field_read_that_a_number_elsewhere_allows_pins_no_other_constructor() {
        let calls = ConstructorCalls::in_main(
            "(let (kept (->solo chosen) spare (->solo chosen))
               (println (len (vec (->duo (:item kept) (:item spare)))))
               (println (len (vec (->duo 1 2))))
               (println (:size (->sized seven eight 1))))",
        );
        assert!(calls.stays_generic("make-sized"));
    }

    #[test]
    fn reads_of_a_field_without_a_function_pin_no_other_constructor() {
        let calls = ConstructorCalls::in_main(
            "(let (kept (->solo (vec 1)) spare (->solo (vec 2)))
               (println (len (vec (->duo (:item kept) (:item spare)))))
               (println (:size (->sized seven eight 1))))",
        );
        assert!(calls.stays_generic("make-sized"));
    }
}
