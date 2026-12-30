use super::access::Access;
use super::call_target::CallTarget;
use super::fields::field_trait_arguments::FieldTraitArguments;
use super::instantiation::Instantiation;
use super::need::Need;
use super::node_id::NodeId;
use super::parameters::lent_argument::LentArgument;
use super::place_writes::PlaceWrites;
use super::representation::Representation;
use super::scheme_position::SchemePosition;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::text_position::TextPositions;
use super::text_value::TextValue;
use super::transfer::Transfer;
use super::type_path::{PathParts, TypePath};
use super::value_parts::ValueParts;
use super::walk_context::WalkContext;
use crate::core::ReferenceKind;
use crate::source::Span;
use crate::types::{GenericId, PassedCall, Type, TypedExpr, TypedExprKind};

pub struct ArgumentFlows<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
    call: &'c TypedExpr,
    values: &'c [TextValue],
}

impl<'c, 'w, 'p> ArgumentFlows<'c, 'w, 'p> {
    pub fn new(
        context: &'c mut WalkContext<'w, 'p>,
        call: &'c TypedExpr,
        values: &'c [TextValue],
    ) -> Self {
        Self {
            context,
            call,
            values,
        }
    }

    pub fn flow(
        mut self,
        target: &dyn CallTarget<'_>,
        instantiation: Instantiation<'_>,
        index: usize,
    ) {
        if let Some(whole) = instantiation.whole_generic() {
            self.share_field_traits((target, whole.0), index);
            self.whole_generic_argument(target, whole, index);
        } else if let Some(parameter) = target.parameter(index) {
            self.hand_to_parameter(&parameter, (&instantiation, index));
        }
        for position in instantiation.positions() {
            self.argument_position(target, &position, index);
        }
    }

    fn hand_to_parameter(
        &mut self,
        parameter: &Slot,
        (instantiation, index): (&Instantiation<'_>, usize),
    ) {
        let ty = instantiation.instantiated();
        let values = self.values;
        let value = &values[index];
        if matches!(ty, Type::Mut(..)) || self.passes_mutably(index) {
            self.share_place(parameter, value);
            return;
        }
        let elements = TextPositions::elements(ty);
        let mut shared = ValueParts::of(value).top();
        for (path, node) in value.nested() {
            if elements.contains(path) {
                let element = TextValue::from(Source::Slot(*node), self.argument_span(index));
                (self.context).receive_element((parameter, path), &element);
            } else if !instantiation.varies_at(path) {
                shared = shared.nesting(path.clone(), *node);
            }
        }
        self.pour(parameter, &shared);
    }

    fn argument_span(&self, index: usize) -> Span {
        PassedCall::of(self.call)
            .and_then(|call| call.arguments.get(index))
            .map_or(self.call.span, |argument| argument.value.span)
    }

    fn share_place(&mut self, parameter: &Slot, value: &TextValue) {
        self.pour(parameter, value);
        let parameter = self.context.nodes().node(parameter.clone());
        for (source, _, _) in value.sources() {
            if let Source::Slot(place) = source {
                self.context.nodes().unite(parameter, *place);
            }
        }
    }

    fn passes_mutably(&self, index: usize) -> bool {
        let Some(PassedCall { arguments, .. }) = PassedCall::of(self.call) else {
            return false;
        };
        arguments
            .get(index)
            .is_some_and(|argument| matches!(argument.value.ty, Type::Mut(..)))
    }

    fn whole_generic_argument(
        &mut self,
        target: &dyn CallTarget<'_>,
        (generic, access): (GenericId, Access),
        index: usize,
    ) {
        let values = self.values;
        let value = &values[index];
        let variable = Slot::from(SlotOwner::Variable(
            self.context.scope().site(self.call),
            generic,
        ));
        let traits = self.context.scope().program().traits();
        if !value.sources().is_empty() && target.scheme().bounds().need_owned_text(generic, traits)
        {
            let node = self.context.nodes().node(variable.clone());
            self.context.nodes().require(node, Need::OwnedOrMixed);
        }
        match access {
            Access::Mutable => {
                PlaceWrites::new(self.context, self.call).through_variable(variable, value)
            }
            Access::Direct | Access::Referenced if self.views_text_at(target, index) => {
                self.pour(&variable, &value.clone().transferred(Transfer::View))
            }
            Access::Direct if self.lends_a_temporary(index) => {
                self.pour(&variable, value);
                let node = self.context.nodes().node(variable);
                self.context.nodes().require(node, Need::Given);
            }
            Access::Direct | Access::Referenced => self.pour(
                &variable,
                &value.clone().transferred(Transfer::lending(access)),
            ),
        }
    }

    fn share_field_traits(
        &mut self,
        (target, generic): (&dyn CallTarget<'_>, GenericId),
        index: usize,
    ) {
        let bounds = target.scheme().bounds().of(generic);
        let given = PassedCall::of(self.call).and_then(|call| call.arguments.get(index));
        if let Some(argument) = given {
            let variable = Slot::from(SlotOwner::Variable(
                self.context.scope().site(self.call),
                generic,
            ));
            FieldTraitArguments::new(bounds, &argument.value.ty).share(self.context, &variable);
        }
    }

    fn lends_a_temporary(&self, index: usize) -> bool {
        let Some(PassedCall { arguments, .. }) = PassedCall::of(self.call) else {
            return false;
        };
        (arguments.get(index)).is_some_and(|argument| Self::gives_a_temporary(&argument.value))
    }

    fn gives_a_temporary(value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Borrow(ReferenceKind::Shared, lent) => !lent.is_place(),
            TypedExprKind::Control(control) => {
                (control.results().into_iter()).any(Self::gives_a_temporary)
            }
            _ => false,
        }
    }

    fn views_text_at(&self, target: &dyn CallTarget<'_>, index: usize) -> bool {
        let Some(PassedCall { arguments, .. }) = PassedCall::of(self.call) else {
            return false;
        };
        target.scheme().signature().is_some_and(|(declared, _)| {
            (self.context.scope()).places_a_view_at((arguments, declared), index)
        })
    }

    fn argument_position(
        &mut self,
        target: &dyn CallTarget<'_>,
        position: &SchemePosition,
        index: usize,
    ) {
        let values = self.values;
        let value = &values[index];
        match position {
            SchemePosition::Generic { outer, .. } if outer.is_top() => {}
            SchemePosition::Generic {
                generic,
                inner,
                access: Access::Referenced,
                ..
            } if inner.is_top() && self.gives_to_a_function((target, index), &position.path()) => {
                if let Some(parameter) = Self::nested_at(value, &position.path()) {
                    let variable = self.variable_node(*generic, inner);
                    self.lend_to(parameter, variable);
                }
            }
            SchemePosition::Generic {
                generic,
                inner,
                access,
                ..
            } => {
                if let Some(argument) = Self::nested_at(value, &position.path()) {
                    if *access == Access::Referenced && inner.is_top() {
                        self.context.marks().refer_to(argument);
                    }
                    let variable = self.variable_node(*generic, inner);
                    self.context.nodes().require(variable, Need::Given);
                    self.context.nodes().unite(variable, argument);
                }
            }
            SchemePosition::Written { written, path } if path.is_top() => {
                self.top_written_argument(target, *written, index)
            }
            SchemePosition::Written { .. } => {}
        }
    }

    fn gives_to_a_function(
        &self,
        (target, index): (&dyn CallTarget<'_>, usize),
        path: &TypePath,
    ) -> bool {
        let declared = target
            .scheme()
            .signature()
            .and_then(|(declared, _)| declared.get(index));
        matches!(declared, Some(Type::Function(..))) && !PathParts::of(path).start_in_a_result()
    }

    fn lend_to(&mut self, parameter: NodeId, variable: NodeId) {
        let lent = TextValue::from(Source::Slot(variable), self.call.span);
        let parameter = self.context.nodes().slot(parameter).clone();
        self.pour(&parameter, &lent.transferred(Transfer::Refer));
    }

    fn top_written_argument(
        &mut self,
        target: &dyn CallTarget<'_>,
        written: Representation,
        index: usize,
    ) {
        let values = self.values;
        let value = &values[index];
        match written {
            Representation::Owned => self.pour_owned_argument(target, value),
            Representation::Mutable if target.changes_in_place() => {
                PlaceWrites::new(self.context, self.call).in_place(value)
            }
            Representation::Lent if target.writes_text_at(index) => {
                LentArgument::new(value, index).lend(self.context, (target, self.call))
            }
            _ => {}
        }
    }

    fn pour_owned_argument(&mut self, target: &dyn CallTarget<'_>, value: &TextValue) {
        if let Some(owner) = target.owned_argument(self.context.scope().site(self.call)) {
            let argument = Slot::from(owner);
            self.pour(&argument, value);
            let node = self.context.nodes().node(argument);
            self.context.nodes().require(node, Need::Owned);
        }
    }

    fn nested_at(value: &TextValue, path: &TypePath) -> Option<NodeId> {
        value
            .nested()
            .iter()
            .find(|(nested, _)| nested == path)
            .map(|(_, node)| *node)
    }

    fn variable_node(&mut self, generic: GenericId, inner: &TypePath) -> NodeId {
        let slot = Slot::new(
            SlotOwner::Variable(self.context.scope().site(self.call), generic),
            inner.clone(),
        );
        self.context.nodes().node(slot)
    }

    fn pour(&mut self, slot: &Slot, value: &TextValue) {
        self.context.receive(slot, value);
    }
}
