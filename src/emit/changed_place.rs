use super::argument_role::ArgumentRole;
use super::field_trait_path::FieldTraitPath;
use super::fragment::{Code, Precedence};
use crate::core::{BindingId, FieldLabel, ModuleId};
use crate::types::{
    Borrow, ChangedRoot, LentPlaces, Type, TypedArgument, TypedExpr, TypedExprKind, TypedStructExpr,
};

pub(super) struct ChangedPlace<'e> {
    root: &'e TypedExpr,
    steps: Vec<Step<'e>>,
}

enum Step<'e> {
    Getter(&'e FieldLabel),
    Member(&'e FieldLabel),
}

impl<'e> ChangedPlace<'e> {
    pub(super) fn of_argument(argument: &'e TypedArgument) -> Option<Self> {
        Self::of(ChangedRoot::place_changed_by(argument, None)?)
    }

    pub(super) fn of(place: &'e TypedExpr) -> Option<Self> {
        (Self::calls_a_getter(place) && place.place_root().is_some()).then(|| Self::reached(place))
    }

    fn calls_a_getter(place: &TypedExpr) -> bool {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) = &place.kind else {
            return false;
        };
        LentPlaces::reads_through_getter(&owner.ty) || Self::calls_a_getter(owner)
    }

    fn reached(place: &'e TypedExpr) -> Self {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &place.kind else {
            return Self {
                root: place,
                steps: Vec::new(),
            };
        };
        let mut reached = Self::reached(owner);
        let through_getter = LentPlaces::reads_through_getter(&owner.ty);
        (reached.steps).push(if through_getter {
            Step::Getter(label)
        } else {
            Step::Member(label)
        });
        reached
    }

    pub(super) fn read_by(arguments: &'e [TypedArgument]) -> Option<Vec<TypedArgument>> {
        let changes = |argument: &'e TypedArgument| Self::of_argument(argument).is_some();
        let read = |argument: &TypedArgument| match ChangedRoot::place_changed_by(argument, None) {
            Some(place) => TypedArgument {
                value: place.clone(),
                borrow: Borrow::None,
            },
            None => argument.clone(),
        };
        (arguments.iter().any(changes)).then(|| arguments.iter().map(read).collect())
    }

    pub(super) fn last_read_beside(template: &str, arguments: &[TypedArgument]) -> Option<usize> {
        let changed: Vec<BindingId> = (arguments.iter())
            .filter_map(|argument| ChangedPlace::of_argument(argument)?.root.place_root())
            .collect();
        if changed.is_empty() {
            return None;
        }
        let read_after_the_loan = Self::without_assigned_value(template, arguments);
        read_after_the_loan.iter().rposition(|argument| {
            let reads = |root: &BindingId| argument.value.mentions_local(*root);
            ChangedRoot::of_argument(argument).is_none() && changed.iter().any(reads)
        })
    }

    fn without_assigned_value<'a>(
        template: &str,
        arguments: &'a [TypedArgument],
    ) -> &'a [TypedArgument] {
        match arguments.split_last() {
            Some((_, rest)) if template.ends_with(&format!(" = {{{}}}", rest.len())) => rest,
            _ => arguments,
        }
    }

    pub(super) fn root(&self) -> &'e TypedExpr {
        self.root
    }

    pub(super) fn code(&self, root: Code, paths: &FieldTraitPath, module: ModuleId) -> ChangedCode {
        let root = ChangedCode {
            code: root,
            is_reference: matches!(self.root.ty, Type::Mut(..)),
        };
        self.steps.iter().fold(root, |owner, step| match step {
            Step::Getter(label) => {
                let getter = (paths.changing_getter(&label.name, module))
                    .expect("a change of a generic owner has a field trait");
                owner.lent_by(&getter)
            }
            Step::Member(label) => owner.member(label.rust_name()),
        })
    }
}

pub(super) struct ChangedCode {
    code: Code,
    is_reference: bool,
}

impl ChangedCode {
    fn lent_by(self, getter: &str) -> Self {
        let call = vec![
            Code::atom(format!("{getter}(")),
            self.reference(),
            Code::atom(")"),
        ];
        Self {
            code: Code::joined(call, Precedence::Atom),
            is_reference: true,
        }
    }

    fn member(self, name: impl std::fmt::Display) -> Self {
        let member = vec![self.code, Code::atom(format!(".{name}"))];
        Self {
            code: Code::joined_outside_delimiters(member, Precedence::Atom),
            is_reference: false,
        }
    }

    pub(super) fn in_role(self, role: ArgumentRole) -> Code {
        match role {
            ArgumentRole::Receiver | ArgumentRole::FieldOwner | ArgumentRole::IndexReceiver => {
                self.code
            }
            ArgumentRole::MutPlace if self.is_reference => Self::prefixed("*", self.code),
            ArgumentRole::MutPlace => self.code,
            _ => self.reference(),
        }
    }

    pub(super) fn reference(self) -> Code {
        if self.is_reference {
            self.code
        } else {
            Self::prefixed("&mut ", self.code)
        }
    }

    fn prefixed(prefix: &str, code: Code) -> Code {
        Code::joined_outside_delimiters(vec![Code::atom(prefix), code], Precedence::Prefix)
    }
}
