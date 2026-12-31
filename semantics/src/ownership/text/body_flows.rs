use super::assignment_flows::AssignmentFlows;
use super::assoc_flows::AssocFlows;
use super::binding_owners::BindingOwners;
use super::call_flows::CallFlows;
use super::callee::Callee;
use super::closure_slots::{ClosureSlots, ClosureUse};
use super::construction_flows::ConstructionFlows;
use super::elements::text_content::TextContent;
use super::global_reads::GlobalReads;
use super::meetings::result_meetings::ResultMeetings;
use super::parameter_pins::ParameterPins;
use super::path_slots::PathSlots;
use super::pattern_flows::PatternFlows;
use super::place_writes::PlaceWrites;
use super::reaching_text::ReachingText;
use super::return_targets::{ReturnTarget, ReturnTargets};
use super::slot::Slot;
use super::slot_listing::SlotListing;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::text_position::TextPositions;
use super::text_read::TextRead;
use super::text_value::TextValue;
use super::transfer::Transfer;
use super::try_flows::TryFlows;
use super::walk_context::WalkContext;
use crate::core::{BindingId, FieldLabel, Literal, ReferenceKind};
use crate::types::{
    AccessPath, PassedCall, TryErrorConversion, Type, TypedBinder, TypedBlock, TypedBodyItem,
    TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr,
};

pub struct BodyFlows<'b, 'p> {
    context: WalkContext<'b, 'p>,
    listing: &'b mut SlotListing,
    function: BindingId,
    owners: BindingOwners,
    returns: ReturnTargets,
}

impl<'b, 'p> BodyFlows<'b, 'p> {
    pub fn new(
        context: WalkContext<'b, 'p>,
        listing: &'b mut SlotListing,
        function: BindingId,
    ) -> Self {
        let returns = ReturnTargets::of(function, context.scope().program());
        Self {
            context,
            listing,
            function,
            owners: BindingOwners::default(),
            returns,
        }
    }

    pub fn walk(mut self, lambda: &TypedLambda) {
        for parameter in &lambda.params {
            self.owners.add_parameter(parameter.binding);
            let owner = SlotOwner::Parameter(parameter.binding);
            self.listing.list(&owner, &parameter.ty);
            let names = self.context.scope().program().names();
            if !names.is_generated(self.function) {
                ParameterPins::new(&mut self.context).pin_written(owner, parameter);
            }
        }
        let value = self.block(&lambda.body);
        let result = self.returns.function().clone();
        if TextPositions::holds_text(&result.ty) {
            self.listing.list(&result.owner, &result.ty);
            ResultMeetings::new(&mut self.context).returned(self.function, (result, &value));
        }
    }

    pub fn walk_value(mut self, expr: &TypedExpr) {
        let owner = SlotOwner::Global(self.function);
        self.listing.list(&owner, &expr.ty);
        let value = self.value(expr);
        self.context.receive(&Slot::from(owner), &value);
    }

    pub fn value(&mut self, expr: &TypedExpr) -> TextValue {
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.leaf(leaf, expr),
            TypedExprKind::Fn(lambda) => self.closure(lambda, expr, ClosureUse::Free),
            _ if let Some(call) = PassedCall::of(expr) => self.passed(expr, call),
            TypedExprKind::Recur(arguments) => {
                self.recur(arguments.iter().map(|argument| &argument.value))
            }
            TypedExprKind::Borrow(ReferenceKind::Shared, inner)
                if !matches!(inner.ty, Type::Mut(..)) =>
            {
                self.value(inner).transferred(Transfer::Refer)
            }
            TypedExprKind::Borrow(_, inner) | TypedExprKind::Deref(inner) => self.value(inner),
            _ => self.built(expr),
        }
    }

    fn built(&mut self, expr: &TypedExpr) -> TextValue {
        match &expr.kind {
            TypedExprKind::Control(control) => {
                let value = self.control(control);
                ResultMeetings::new(&mut self.context).branches(control, (expr, &value));
                value
            }
            TypedExprKind::Struct(structure) => self.structure(structure, expr),
            TypedExprKind::Variant(binding, payloads, order) => {
                let values = self.values(payloads.iter());
                let placed: Vec<(usize, TextValue)> = (values.into_iter().enumerate())
                    .map(|(written, value)| (order.field_of(written), value))
                    .collect();
                ConstructionFlows::new(&mut self.context, expr).variant(*binding, &placed)
            }
            TypedExprKind::Try { value, conversion } => self.tried(value, *conversion, expr),
            TypedExprKind::Assoc(base, path, item) => self.associated(base, (path, item), expr),
            _ => {
                expr.children().into_iter().for_each(|child| {
                    self.value(child);
                });
                TextValue::default()
            }
        }
    }

    fn passed(&mut self, expr: &TypedExpr, call: PassedCall<'_>) -> TextValue {
        let PassedCall { callee, arguments } = call;
        let fixed = Callee::new(self.context.scope().program()).closure_use(callee);
        let values: Vec<TextValue> = (arguments.iter())
            .map(|argument| {
                let value = match &argument.value.kind {
                    TypedExprKind::Fn(lambda) => self.closure(lambda, &argument.value, fixed),
                    _ => self.value(&argument.value),
                };
                value.transferred(Transfer::from(argument))
            })
            .collect();
        for (argument, value) in arguments.iter().zip(&values) {
            if self.owners.writes_a_parameter(&argument.value) {
                PlaceWrites::new(&mut self.context, expr).into_parameter(value);
            }
        }
        match &expr.kind {
            TypedExprKind::Assign(assignment) => {
                AssignmentFlows::new(&mut self.context, expr, assignment).value(&values)
            }
            _ => self.called(expr, callee, &values),
        }
    }

    fn called(&mut self, expr: &TypedExpr, callee: &TypedExpr, values: &[TextValue]) -> TextValue {
        let function_value = self.function_value(callee);
        if TextContent(&callee.ty).is_ruled_out() {
            return TextValue::default();
        }
        let flows = CallFlows::new(&mut self.context, expr, values);
        match function_value {
            Some(owner) => flows.function_value(callee, owner),
            None => flows.value(callee),
        }
    }

    fn function_value(&mut self, callee: &TypedExpr) -> Option<SlotOwner> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(self.owners.owner(*binding)),
            TypedExprKind::Leaf(_) => None,
            _ => {
                let value = self.value(callee);
                let owner = SlotOwner::Value(self.context.scope().site(callee));
                self.context.receive(&Slot::from(owner.clone()), &value);
                Some(owner)
            }
        }
    }

    fn leaf(&mut self, leaf: &TypedLeaf, expr: &TypedExpr) -> TextValue {
        match leaf {
            TypedLeaf::Literal(Literal::String(_)) => {
                TextValue::from(Source::Text(ReachingText::STATIC), expr.span)
            }
            TypedLeaf::Local(binding) if TextPositions::holds_text(&expr.ty) => {
                let owner = Slot::from(self.owners.owner(*binding));
                self.context
                    .read(&owner, TextRead::of(expr, Transfer::Move))
            }
            TypedLeaf::Global(name, _) => GlobalReads::new(&mut self.context, expr).value(*name),
            _ => TextValue::default(),
        }
    }

    fn closure(
        &mut self,
        lambda: &TypedLambda,
        expr: &TypedExpr,
        closure_use: ClosureUse,
    ) -> TextValue {
        let slots = ClosureSlots::new(lambda, (expr, self.context.scope().site(expr)), closure_use);
        slots.list(self.listing);
        self.owners.add_closure_parameters(slots.free_parameters());
        self.returns.enter(ReturnTarget {
            owner: slots.result(),
            ty: slots.result_type().clone(),
        });
        self.owners.enter_closure(lambda);
        let body = self.block(&lambda.body);
        self.owners.leave_closure();
        self.returns.leave();
        slots.close(&mut self.context, &body)
    }

    fn recur<'e>(&mut self, arguments: impl Iterator<Item = &'e TypedExpr>) -> TextValue {
        let parameters = self.owners.repeated_parameters().to_vec();
        for (parameter, argument) in parameters.into_iter().zip(arguments) {
            let value = self.value(argument);
            let owner = self.owners.owner(parameter);
            self.context.receive(&Slot::from(owner), &value);
        }
        TextValue::default()
    }

    fn block(&mut self, block: &TypedBlock) -> TextValue {
        let mut last = TextValue::default();
        for item in &block.items {
            last = match item {
                TypedBodyItem::Let(binder, init) => self.bind(binder, init),
                TypedBodyItem::Expr(expr) => self.value(expr),
            };
        }
        last
    }

    fn bind(&mut self, binder: &TypedBinder, init: &TypedExpr) -> TextValue {
        let value = self.value(init);
        if TextPositions::holds_text(&binder.ty) {
            let owner = SlotOwner::Local(binder.binding);
            self.listing.list(&owner, &binder.ty);
            ParameterPins::new(&mut self.context).pin_written(owner.clone(), binder);
            self.context.receive(&Slot::from(owner), &value);
        }
        TextValue::default()
    }

    fn control(&mut self, control: &TypedControl) -> TextValue {
        match control {
            TypedControl::Block(block) => self.block(block),
            TypedControl::If(test, then, otherwise) => {
                self.value(test);
                let then = self.value(then);
                then.merged(self.value(otherwise))
            }
            TypedControl::Match(matched) => {
                let scrutinee = self.value(&matched.value);
                matched
                    .arms
                    .iter()
                    .fold(TextValue::default(), |value, arm| {
                        PatternFlows::new(&mut self.context, &matched.value.ty).bind_arm(
                            self.listing,
                            &arm.pattern,
                            &scrutinee,
                        );
                        value.merged(self.block(&arm.body))
                    })
            }
        }
    }

    fn structure(&mut self, structure: &TypedStructExpr, expr: &TypedExpr) -> TextValue {
        match structure {
            TypedStructExpr::New(binding, fields) => {
                self.fields((*binding, TextValue::default()), fields, expr)
            }
            TypedStructExpr::Update(binding, base, fields) => {
                let base = self.value(base);
                self.fields((*binding, base), fields, expr)
            }
            TypedStructExpr::Field(owner, label) => {
                let value = self.value(owner);
                ConstructionFlows::new(&mut self.context, expr)
                    .field_read((&value, &owner.ty), label)
            }
        }
    }

    fn fields(
        &mut self,
        (binding, base): (BindingId, TextValue),
        fields: &[(FieldLabel, TypedExpr)],
        expr: &TypedExpr,
    ) -> TextValue {
        let values = self.values(fields.iter().map(|(_, value)| value));
        let labeled: Vec<(&FieldLabel, TextValue)> =
            fields.iter().map(|(label, _)| label).zip(values).collect();
        ConstructionFlows::new(&mut self.context, expr).fields(binding, &base, &labeled)
    }

    fn values<'e>(&mut self, exprs: impl Iterator<Item = &'e TypedExpr>) -> Vec<TextValue> {
        exprs.map(|expr| self.value(expr)).collect()
    }

    fn tried(
        &mut self,
        value: &TypedExpr,
        conversion: TryErrorConversion,
        expr: &TypedExpr,
    ) -> TextValue {
        let tried = self.value(value);
        let returned = self.returns.innermost().clone();
        let mut flows = TryFlows::new(&mut self.context, expr.span);
        match conversion {
            TryErrorConversion::Identity => flows.propagate(&tried, &returned.owner),
            TryErrorConversion::Converted => flows.convert(&tried, (&value.ty, &returned.ty)),
        }
        flows.payload(&tried)
    }

    fn associated(
        &mut self,
        base: &TypedExpr,
        (path, item): (&AccessPath<TypedExpr>, &TypedExpr),
        expr: &TypedExpr,
    ) -> TextValue {
        let base = self.value(base);
        let path = path.map_keys(|key| self.value(key));
        let item = self.value(item);
        let slots = PathSlots::new(&path, self.context.scope().program().types());
        AssocFlows::new(&mut self.context, expr).value(&base, (&slots, &item))
    }
}
