use super::function_slots::FunctionSlots;
use super::need::Need;
use super::node_id::NodeId;
use super::reaching_text::ReachingText;
use super::representation::Representation;
use super::scheme_position::SchemePosition;
use super::scheme_positions::SchemePositions;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::text_position::TextPositions;
use super::text_read::TextRead;
use super::text_value::TextValue;
use super::transfer::Transfer;
use super::type_path::TypePath;
use super::walk_context::WalkContext;
use crate::core::BindingId;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub struct GlobalReads<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
    expr: &'c TypedExpr,
}

impl<'c, 'w, 'p> GlobalReads<'c, 'w, 'p> {
    pub fn new(context: &'c mut WalkContext<'w, 'p>, expr: &'c TypedExpr) -> Self {
        Self { context, expr }
    }

    pub fn value(mut self, binding: BindingId) -> TextValue {
        let program = self.context.scope().program();
        if program.written().is_value(binding) {
            let global = Slot::from(SlotOwner::Global(binding));
            self.pin_template_value(binding);
            return self
                .context
                .read(&global, TextRead::of(self.expr, Transfer::Refer));
        }
        match program
            .definitions()
            .get(binding)
            .map(|definition| &definition.value.kind)
        {
            Some(TypedExprKind::Fn(lambda)) => {
                let varying = self.varying(binding);
                self.function(binding, (lambda, &varying))
            }
            Some(TypedExprKind::Leaf(TypedLeaf::Rust(..))) => self.template(binding),
            _ => TextValue::default(),
        }
    }

    fn pin_template_value(&mut self, binding: BindingId) {
        let definition = self.context.scope().program().definitions().get(binding);
        let Some(definition) = definition else { return };
        if !matches!(
            &definition.value.kind,
            TypedExprKind::Leaf(TypedLeaf::Rust(..))
        ) {
            return;
        }
        for position in TextPositions::written_out(&definition.scheme.body) {
            if let Some(need) = Need::written(position.written) {
                let slot = Slot::new(SlotOwner::Global(binding), position.path);
                let node = self.context.nodes().node(slot);
                self.context.nodes().require(node, need);
            }
        }
    }

    fn varying(&self, binding: BindingId) -> Vec<(TypePath, Slot)> {
        let definition = self.context.scope().program().definitions().get(binding);
        let positions = definition.map_or_else(Vec::new, |definition| {
            SchemePositions::of(&definition.scheme.body, &self.expr.ty)
        });
        let site = self.context.scope().site(self.expr);
        (positions.iter())
            .filter_map(|position| match position {
                SchemePosition::Generic { generic, inner, .. } => {
                    let variable = SlotOwner::Variable(site, *generic);
                    Some((position.path(), Slot::new(variable, inner.clone())))
                }
                SchemePosition::Written { .. } => None,
            })
            .collect()
    }

    fn function(
        mut self,
        binding: BindingId,
        (lambda, varying): (&TypedLambda, &[(TypePath, Slot)]),
    ) -> TextValue {
        let Type::Function(_, parameters, result) = &self.expr.ty else {
            return TextValue::default();
        };
        let parameters = lambda
            .params
            .iter()
            .zip(parameters)
            .map(|(parameter, ty)| (SlotOwner::Parameter(parameter.binding), ty))
            .collect();
        let result = (SlotOwner::Result(binding), result.as_ref());
        let slots = FunctionSlots::new(parameters, result).positions();
        (slots.into_iter()).fold(TextValue::default(), |value, (path, slot, _)| {
            let node = match varying.iter().find(|(varying, _)| *varying == path) {
                Some((_, variable)) => Some(self.instantiated(variable)),
                None => self.handed_through_a_wrapper(&path, &slot),
            };
            value.nesting(
                path,
                node.unwrap_or_else(|| self.context.nodes().node(slot)),
            )
        })
    }

    fn instantiated(&mut self, variable: &Slot) -> NodeId {
        let node = self.context.nodes().node(variable.clone());
        self.context.nodes().require(node, Need::Given);
        node
    }

    fn handed_through_a_wrapper(&mut self, path: &TypePath, declared: &Slot) -> Option<NodeId> {
        let viewed = declared.parameter()?;
        self.context.scope().may_view(viewed).then(|| {
            let site = self.context.scope().site(self.expr);
            let given = Slot::new(SlotOwner::Value(site), path.clone());
            let node = self.context.nodes().node(given);
            self.context.nodes().require(node, Need::Given);
            let handed = TextValue::from(Source::Slot(node), self.expr.span);
            self.context.receive(declared, &handed);
            node
        })
    }

    fn template(mut self, binding: BindingId) -> TextValue {
        self.created_text()
            .into_iter()
            .chain(self.viewed_parameters(binding))
            .fold(TextValue::default(), |value, (path, node)| {
                value.nesting(path, node)
            })
    }

    fn created_text(&mut self) -> Vec<(TypePath, NodeId)> {
        let Type::Function(_, _, result) = &self.expr.ty else {
            return Vec::new();
        };
        TextPositions::of(result)
            .into_iter()
            .filter(|position| position.written == Representation::Owned)
            .map(|position| {
                let path = FunctionSlots::result_path().joined(&position.path);
                let slot = self.value_slot(path.clone());
                let made = TextValue::from(Source::Text(ReachingText::OWNED), self.expr.span);
                self.context.receive(&slot, &made);
                (path, self.context.nodes().node(slot))
            })
            .collect()
    }

    fn viewed_parameters(&mut self, binding: BindingId) -> Vec<(TypePath, NodeId)> {
        let program = self.context.scope().program();
        let written = (program.definitions().get(binding))
            .and_then(|definition| definition.scheme.body.parameters())
            .unwrap_or_default();
        (written.iter().enumerate())
            .filter(|(_, parameter)| parameter.without_written_lifetimes() == Type::str_ref())
            .map(|(position, _)| {
                let path = FunctionSlots::parameter_path(position);
                let nested = self.value_slot(path.clone());
                let node = self.context.nodes().node(nested);
                self.context.nodes().require(node, Need::View);
                (path, node)
            })
            .collect()
    }

    fn value_slot(&self, path: TypePath) -> Slot {
        Slot::new(SlotOwner::Value(self.context.scope().site(self.expr)), path)
    }
}
