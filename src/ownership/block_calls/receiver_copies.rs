use crate::core::BindingId;
use crate::ownership::undecided_copies::UndecidedCopies;
use crate::types::{CopyRules, Type, TypeDeclarations, TypedProgram};

pub(super) struct ReceiverCopies<'p> {
    copy: CopyRules<'p>,
    types: &'p TypeDeclarations,
}

impl<'p> ReceiverCopies<'p> {
    pub(super) fn of(program: &'p TypedProgram) -> Self {
        Self {
            copy: CopyRules::new(&program.declarations, &program.generics),
            types: program.declarations.types(),
        }
    }

    pub(super) fn may_be_made_of(&self, lent: &Type) -> bool {
        match lent {
            Type::Mut(_, place) => self.may_copy_out_of(place),
            place => self.may_copy_out_of(place),
        }
    }

    fn may_copy_out_of(&self, place: &Type) -> bool {
        match place {
            Type::Named(owner, contents) if self.is_box(*owner) => {
                contents.iter().any(|content| self.may_copy_out_of(content))
            }
            _ => self.may_copy(place),
        }
    }

    fn is_box(&self, owner: BindingId) -> bool {
        self.types.rust_types().is_box(owner)
    }

    fn may_copy(&self, ty: &Type) -> bool {
        let undecided = UndecidedCopies::new(&self.copy, self.types);
        (self.copy.path_rules()).hold_when(ty, |part| match part {
            Type::Function(..) => Some(true),
            _ => undecided.include(part).then_some(true),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ReceiverCopies;
    use crate::ownership::lambda_source::LambdaSource;

    struct ReceiverFixture;

    impl ReceiverFixture {
        fn may_copy(ty: &str) -> bool {
            let source = LambdaSource::new(&format!(
                "(deftype instant (rust \"std::time::Instant\"))\n(defenum order (rust \"std::cmp::Ordering\") less equal greater)\n(defstruct bag :items (vec int))\n(def made (rust \"unused\" (where ('a) (fn () {ty}))))\n(defn main ()\n  (local found (made)))"
            ));
            ReceiverCopies::of(source.program()).may_be_made_of(&source.bound("found").ty)
        }
    }

    #[test]
    fn a_receiver_that_rust_can_copy_is_found() {
        for ty in [
            "int",
            "bool",
            "(option int)",
            "(pair int bool)",
            "(box int)",
            "(box (box int))",
            "(fn (int) int)",
            "(option (fn (int) int))",
            "instant",
            "(option instant)",
            "order",
            "(ref 'a (vec int))",
            "(box (ref 'a (vec int)))",
            "(mut 'a (ref 'a (vec int)))",
            "(mut 'a int)",
        ] {
            assert!(ReceiverFixture::may_copy(ty), "{ty}");
        }
    }

    #[test]
    fn a_receiver_that_owns_its_contents_is_never_copied() {
        for ty in [
            "(vec int)",
            "(vec instant)",
            "(vec (fn (int) int))",
            "(box (vec int))",
            "string",
            "(option string)",
            "(hash-map int int)",
            "bag",
            "(mut 'a (vec int))",
        ] {
            assert!(!ReceiverFixture::may_copy(ty), "{ty}");
        }
    }
}
