use super::access::Access;
use super::argument_flows::ArgumentFlows;
use super::call_result_reads::CallResultReads;
use super::call_target::CallTarget;
use super::callee::Callee;
use super::callee_scheme::CalleeScheme;
use super::compound_queries::CompoundQueries;
use super::elements::compared_elements::ComparedElements;
use super::elements::reread_text::RereadText;
use super::elements::text_content::TextContent;
use super::elements::unread_elements::UnreadElements;
use super::function_value::FunctionValue;
use super::instantiation::Instantiation;
use super::need::Need;
use super::node_id::NodeId;
use super::reaching_text::ReachingText;
use super::representation::Representation;
use super::scheme_position::SchemePosition;
use super::short_lived_text::ShortLivedText;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::text_read::TextRead;
use super::text_value::TextValue;
use super::transfer::Transfer;
use super::type_path::{PathParts, TypePath};
use super::walk_context::WalkContext;
use crate::core::ClosureKind;
use crate::types::{GenericId, Type, TypedExpr};

pub struct CallFlows<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
    call: &'c TypedExpr,
    values: &'c [TextValue],
}

impl<'c, 'w, 'p> CallFlows<'c, 'w, 'p> {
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

    pub fn value(self, callee: &TypedExpr) -> TextValue {
        let call = self.call.span;
        self.result_of(callee).spanning(call)
    }

    fn result_of(mut self, callee: &TypedExpr) -> TextValue {
        if let Type::Function(_, parameters, _) = &callee.ty {
            CompoundQueries::new(self.context, self.call).check(parameters, self.values);
        }
        let Some(target) = Callee::new(self.context.scope().program()).of(callee) else {
            return self.unknown_result();
        };
        if let Some(value) = target.inline_value(self.context, self.call, self.values) {
            return value;
        }
        ComparedElements::new(self.context, self.call).unite(target.scheme(), &callee.ty);
        match &callee.ty {
            Type::Function(_, parameters, result) => {
                self.through(target.as_ref(), (parameters, result))
            }
            _ => self.unknown_result(),
        }
    }

    pub fn function_value(mut self, callee: &TypedExpr, owner: SlotOwner) -> TextValue {
        let scheme = CalleeScheme::new(&callee.ty, &[]);
        let target = FunctionValue::of_a_closure(scheme, Slot::from(owner));
        match &callee.ty {
            Type::Function(_, parameters, result) => self.through(&target, (parameters, result)),
            _ => self.unknown_result(),
        }
    }

    fn unknown_result(&self) -> TextValue {
        ShortLivedText::of(self.call)
    }

    fn through(
        &mut self,
        target: &dyn CallTarget<'_>,
        (parameters, result): (&[Type], &Type),
    ) -> TextValue {
        let Some((declared_parameters, declared_result)) = target.scheme().signature() else {
            return TextValue::default();
        };
        self.pin_result_only_variables(target, declared_parameters);
        self.mark_viewing_variables(target.scheme(), declared_result);
        self.mark_unread_elements(target.scheme(), (parameters, result), declared_result);
        let arguments = declared_parameters.iter().zip(parameters).zip(self.values);
        for (index, ((declared, instantiated), _)) in arguments.enumerate() {
            ArgumentFlows::new(self.context, self.call, self.values).flow(
                target,
                Instantiation::new(declared, instantiated),
                index,
            );
        }
        self.result(target, Instantiation::new(declared_result, result))
    }

    fn pin_result_only_variables(&mut self, target: &dyn CallTarget<'_>, declared: &[Type]) {
        let traits = self.context.scope().program().traits();
        for generic in target
            .scheme()
            .bounds()
            .variables_needing_owned_text(traits)
        {
            if !declared.iter().any(|parameter| parameter.mentions(generic)) {
                let variable = SlotOwner::Variable(self.context.scope().site(self.call), generic);
                let node = self.context.nodes().node(Slot::from(variable));
                self.context.nodes().require(node, Need::Owned);
            }
        }
    }

    fn mark_unread_elements(
        &mut self,
        scheme: &CalleeScheme<'_>,
        (parameters, result): (&[Type], &Type),
        declared_result: &Type,
    ) {
        if !parameters.iter().any(|part| TextContent(part).is_nested()) {
            return;
        }
        let scope = self.context.scope();
        let callee = Type::Function(
            ClosureKind::Fn,
            parameters.to_vec(),
            Box::new(result.clone()),
        );
        let call = scope.site(self.call);
        let unread = UnreadElements::new(scheme, scope.program().traits())
            .slots((call, &callee), declared_result);
        for element in unread {
            self.view_only(element);
        }
    }

    fn view_only(&mut self, variable: Slot) {
        let node = self.context.nodes().node(variable);
        self.context.marks().view_only(node);
    }

    fn mark_viewing_variables(&mut self, scheme: &CalleeScheme<'_>, result: &Type) {
        let views = self.context.scope().program().types().text_views();
        for generic in scheme.unbounded_variables_taken_once() {
            let viewed = views
                .over_generic_text()
                .viewing_reference_to(&Type::Generic(generic), result)
                .is_some();
            if viewed || !result.mentions(generic) {
                let variable = SlotOwner::Variable(self.context.scope().site(self.call), generic);
                self.view_only(Slot::from(variable));
            }
        }
    }

    fn result(
        &mut self,
        target: &dyn CallTarget<'_>,
        instantiation: Instantiation<'_>,
    ) -> TextValue {
        let ty = instantiation.instantiated();
        let value = match instantiation.whole_generic() {
            Some((generic, access)) => self.read(
                &SlotOwner::Variable(self.context.scope().site(self.call), generic),
                ty,
                Transfer::referring(access),
            ),
            None => target.result().map_or_else(TextValue::default, |slot| {
                let read = TextRead {
                    ty,
                    span: self.call.span,
                    transfer: Transfer::Move,
                };
                let read = self.context.read(&slot, read);
                CallResultReads::new(self.context, self.call).read(read, (target, self.values))
            }),
        };
        instantiation
            .positions()
            .iter()
            .fold(value, |value, position| {
                self.result_position(target, position, value)
            })
    }

    fn result_position(
        &mut self,
        target: &dyn CallTarget<'_>,
        position: &SchemePosition,
        value: TextValue,
    ) -> TextValue {
        match position {
            SchemePosition::Generic { outer, .. } if outer.is_top() => value,
            SchemePosition::Generic {
                generic,
                inner,
                access,
                ..
            } => {
                let nested = self.nested_result(*generic, inner, (&position.path(), *access));
                value.nesting(position.path(), nested)
            }
            SchemePosition::Written { written, path } => {
                match target.made(*written, self.values, self.call.span) {
                    Some(made) => self.placed_result((path, *written), made, value),
                    None => value,
                }
            }
        }
    }

    fn nested_result(
        &mut self,
        generic: GenericId,
        inner: &TypePath,
        (path, access): (&TypePath, Access),
    ) -> NodeId {
        let variable = Slot::new(
            SlotOwner::Variable(self.context.scope().site(self.call), generic),
            inner.clone(),
        );
        let node = self.context.nodes().node(variable);
        match access {
            Access::Direct => node,
            _ if !inner.is_top() || self.rereads_text_at(path) => node,
            _ => {
                let read = Slot::new(
                    SlotOwner::Value(self.context.scope().site(self.call)),
                    path.clone(),
                );
                let reference = TextValue::from(Source::Slot(node), self.call.span)
                    .transferred(Transfer::Refer);
                self.context.receive(&read, &reference);
                let given = self.context.nodes().node(read);
                self.context.nodes().require(given, Need::Given);
                given
            }
        }
    }

    fn rereads_text_at(&mut self, path: &TypePath) -> bool {
        let values = RereadText::of(self.values);
        (PathParts::of(path).reach(&self.call.ty))
            .is_some_and(|read| values.is_decided_with_its_source(read, self.context))
    }

    fn placed_result(
        &mut self,
        (path, written): (&TypePath, Representation),
        made: TextValue,
        value: TextValue,
    ) -> TextValue {
        if path.is_top() {
            return value.merged(made);
        }
        let slot = Slot::new(
            SlotOwner::Value(self.context.scope().site(self.call)),
            path.clone(),
        );
        let node = self.context.nodes().node(slot.clone());
        if written == Representation::Lent {
            let lent = TextValue::from(Source::Text(ReachingText::LENT), self.call.span);
            self.pour(&slot, &lent);
            self.context.nodes().require(node, Need::Lent);
        } else {
            self.pour(&slot, &made.spanning(self.call.span));
        }
        value.nesting(path.clone(), node)
    }

    fn read(&mut self, owner: &SlotOwner, ty: &Type, transfer: Transfer) -> TextValue {
        let read = TextRead {
            ty,
            span: self.call.span,
            transfer,
        };
        self.context.read(&Slot::from(owner.clone()), read)
    }

    fn pour(&mut self, slot: &Slot, value: &TextValue) {
        self.context.receive(slot, value);
    }
}
