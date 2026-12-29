use super::lift_placement::LiftPlacement;
use super::lifted_declaration::LiftedDeclaration;
use super::lifted_temporaries::LiftedTemporaries;
use super::lifted_temporary::LiftedTemporary;
use super::tree_position::TreePosition;
use crate::core::ReferenceKind;
#[cfg(test)]
use crate::types::TypedLeaf;
use crate::types::owners::TemporaryScope;
use crate::types::{Lifetime, RustLeaf, Type, TypedExpr, TypedExprKind};

pub struct AssignedInPlace {
    site: TreePosition,
    lend: LendSite,
    drops: InnerDrops,
}

#[derive(Clone, Copy)]
enum LendSite {
    Argument,
    WrittenBorrow,
}

#[derive(Clone, Copy)]
enum InnerDrops {
    AfterAssignment,
    AfterStatement,
}

impl AssignedInPlace {
    const BLOCK: &'static str = "{{ OWNER = {0}; &OWNER }}";
    const INSERTION: &'static str = "OWNER.insert({0})";
    const OWNER_SLOT: &'static str = "OWNER";

    pub fn of_argument(owner: TreePosition) -> Self {
        Self {
            site: owner,
            lend: LendSite::Argument,
            drops: InnerDrops::AfterAssignment,
        }
    }

    pub fn of_written_borrow(borrow: TreePosition) -> Self {
        Self {
            site: borrow,
            lend: LendSite::WrittenBorrow,
            drops: InnerDrops::AfterAssignment,
        }
    }

    pub fn keeping_statement_drops(self) -> Self {
        Self {
            drops: InnerDrops::AfterStatement,
            ..self
        }
    }

    #[cfg(test)]
    pub fn is_assignment(callee: &TypedExpr) -> bool {
        matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Rust(template))
            if Self::BLOCK
                .split(Self::OWNER_SLOT)
                .all(|part| template.template.contains(part)))
    }

    fn assigned(&self, name: &str, site: TypedExpr) -> TypedExpr {
        let (owned, reference) = self.owned_and_reference(site);
        match self.drops {
            InnerDrops::AfterAssignment => {
                Self::naming_owner(Self::BLOCK, name).called_with(owned, reference)
            }
            InnerDrops::AfterStatement => Self::inserted(name, owned, reference),
        }
    }

    fn inserted(name: &str, owned: TypedExpr, reference: Type) -> TypedExpr {
        let (ty, span) = (owned.ty.clone(), owned.span);
        let slot = Type::Mut(Lifetime::Elided, Box::new(ty.clone()));
        let insertion = Self::naming_owner(Self::INSERTION, name).called_with(owned, slot);
        let kept = TypedExpr {
            kind: TypedExprKind::Deref(Box::new(insertion)),
            ty,
            span,
        };
        TypedExpr {
            kind: TypedExprKind::Borrow(ReferenceKind::Shared, Box::new(kept)),
            ty: reference,
            span,
        }
    }

    fn naming_owner(text: &str, name: &str) -> RustLeaf {
        RustLeaf::new(text.replace(Self::OWNER_SLOT, name))
    }

    fn owned_and_reference(&self, site: TypedExpr) -> (TypedExpr, Type) {
        match (self.lend, site.kind) {
            (LendSite::WrittenBorrow, TypedExprKind::Borrow(_, owned)) => (*owned, site.ty),
            (_, kind) => {
                let owned = TypedExpr { kind, ..site };
                let reference = Type::Ref(Lifetime::Elided, Box::new(owned.ty.clone()));
                (owned, reference)
            }
        }
    }
}

impl LiftPlacement for AssignedInPlace {
    fn inner_scope(&self) -> TemporaryScope {
        TemporaryScope::Statement
    }

    fn position(&self) -> &TreePosition {
        &self.site
    }

    fn take(&self, root: &mut TypedExpr, name: String) -> LiftedTemporary {
        let node = self.site.node_mut(root);
        let placeholder = RustLeaf::new(name.as_str()).typed(node.ty.clone(), node.span);
        let site = std::mem::replace(node, placeholder);
        *node = self.assigned(&name, site);
        LiftedTemporary::declared(match self.drops {
            InnerDrops::AfterAssignment => LiftedDeclaration::Temporary(name),
            InnerDrops::AfterStatement => LiftedDeclaration::EmptySlot(name),
        })
    }

    fn place(&self, temporary: LiftedTemporary, temporaries: &mut LiftedTemporaries) {
        temporaries.declare(temporary);
    }
}

#[cfg(test)]
mod tests {
    use super::AssignedInPlace;
    use crate::core::ReferenceKind;
    use crate::emit::fragment::Code;
    use crate::emit::lift_placement::LiftPlacement;
    use crate::emit::lifted_statement_writer::LiftedStatementWriter;
    use crate::emit::test_program::TestProgram;
    use crate::emit::tree_position::TreePosition;
    use crate::types::{TypedBinder, TypedExpr, TypedExprKind, TypedLeaf};

    struct AssignedFixture {
        program: TestProgram,
    }

    impl AssignedFixture {
        const SOURCE: &str = "
            (defstruct page :title string)
            (type first-letter (fn ((ref str)) (ref str)))
            (defn first-letter (text) (subs text 0 1))
            (type title-of (fn ((ref page)) (ref str)))
            (defn title-of (page) (as-str (:title page)))
            (defn lent (name)
              (local letter (first-letter (as-str (str name \"-x\"))))
              (len letter))
            (defn written (name)
              (local letter (title-of (ref (->page :title (str name)))))
              (len letter))
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
            }
        }

        fn lent_owner(value: &TypedExpr) -> TreePosition {
            let lent = &TestProgram::arguments(value)[0].value;
            let owner = &TestProgram::arguments(lent)[0].value;
            TreePosition::along(&[value, lent, owner])
        }

        fn written_borrow(value: &TypedExpr) -> TreePosition {
            let borrow = &TestProgram::arguments(value)[0].value;
            TreePosition::along(&[value, borrow])
        }

        fn assignment(&self, assigned: &TypedExpr) -> (String, &'static str) {
            let TypedExprKind::Leaf(TypedLeaf::Rust(template)) =
                &TestProgram::callee(assigned).kind
            else {
                panic!("the value is assigned through a template");
            };
            let owned = &TestProgram::arguments(assigned)[0].value;
            (template.template.to_string(), self.program.text(owned))
        }
    }

    impl LiftedStatementWriter for AssignedFixture {
        fn lifted_value(&mut self, value: &TypedExpr) -> Code {
            Code::atom(self.program.text(value))
        }

        fn local_binding(&mut self, _binder: &TypedBinder) -> String {
            unreachable!("a lent argument lifts no local")
        }

        fn kept_binder(&mut self, _binder: &TypedBinder) -> String {
            unreachable!("a lent argument keeps no binder")
        }
    }

    #[test]
    fn assigns_a_lent_argument_where_it_is_written() {
        let fixture = AssignedFixture::new();
        let value = fixture.program.last_let_value("lent");
        let position = AssignedFixture::lent_owner(value);
        let mut rewritten = value.clone();
        let temporary = AssignedInPlace::of_argument(position.clone())
            .take(&mut rewritten, "owner".to_string());
        assert_eq!(
            Code::text_of(&temporary.statement(&mut AssignedFixture::new())),
            "let owner;"
        );
        let assigned = position.node_mut(&mut rewritten);
        assert!(assigned.ty.is_reference());
        assert_eq!(
            fixture.assignment(assigned),
            ("{{ owner = {0}; &owner }}".to_string(), "(str name \"-x\")")
        );
    }

    #[test]
    fn assigns_a_written_borrow_in_place_of_the_borrow() {
        let fixture = AssignedFixture::new();
        let value = fixture.program.last_let_value("written");
        let position = AssignedFixture::written_borrow(value);
        let borrow_type = position.node_mut(&mut value.clone()).ty.clone();
        let mut rewritten = value.clone();
        AssignedInPlace::of_written_borrow(position.clone())
            .take(&mut rewritten, "owner".to_string());
        let assigned = position.node_mut(&mut rewritten);
        assert_eq!(assigned.ty, borrow_type);
        assert_eq!(fixture.assignment(assigned).1, "(->page :title (str name))");
    }

    #[test]
    fn inserts_a_value_whose_parts_drop_after_the_statement() {
        let fixture = AssignedFixture::new();
        let value = fixture.program.last_let_value("lent");
        let position = AssignedFixture::lent_owner(value);
        let mut rewritten = value.clone();
        let temporary = AssignedInPlace::of_argument(position.clone())
            .keeping_statement_drops()
            .take(&mut rewritten, "owner".to_string());
        assert_eq!(
            Code::text_of(&temporary.statement(&mut AssignedFixture::new())),
            "let mut owner = None;"
        );
        let TypedExprKind::Borrow(ReferenceKind::Shared, kept) =
            &position.node_mut(&mut rewritten).kind
        else {
            panic!("the owned value is borrowed");
        };
        let TypedExprKind::Deref(insertion) = &kept.kind else {
            panic!("the borrow reads through the insertion");
        };
        assert_eq!(
            fixture.assignment(insertion),
            ("owner.insert({0})".to_string(), "(str name \"-x\")")
        );
    }
}
