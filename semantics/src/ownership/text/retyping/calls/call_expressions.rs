use std::borrow::Cow;
use std::rc::Rc;

use crate::core::{BindingId, PrimitiveType, RustTemplate};
use crate::ownership::text::elements::text_content::TextContent;
use crate::ownership::text::retyping::calls::call_retyping::CallRetyping;
use crate::ownership::text::retyping::calls::inline_retyping::InlineRetyping;
use crate::ownership::text::retyping::calls::passed_text::{LayerRemoval, PassedText};
use crate::ownership::text::retyping::calls::reinstantiation::Reinstantiation;
use crate::ownership::text::retyping::layers::coerced_layers::CoercedLayers;
use crate::ownership::text::retyping::retype_expression::RetypeExpression;
use crate::ownership::text::retyping::retyped_bindings::RetypedBindings;
use crate::ownership::text::retyping::retyping_scope::RetypingScope;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_program::site::Site;
use crate::ownership::text::text_types::TextTypes;
use crate::ownership::text::text_view_node::TextViewNode;
use crate::types::{
    CopyRules, GenericId, Scheme, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
};

pub struct CallExpressions<'c, 'g> {
    scope: &'c RetypingScope<'c, 'g>,
    bindings: &'c RetypedBindings<'c, 'g>,
    expressions: &'c dyn RetypeExpression,
}

impl<'c, 'g> CallExpressions<'c, 'g> {
    pub fn new(
        scope: &'c RetypingScope<'c, 'g>,
        bindings: &'c RetypedBindings<'c, 'g>,
        expressions: &'c dyn RetypeExpression,
    ) -> Self {
        Self {
            scope,
            bindings,
            expressions,
        }
    }

    pub fn retype(&self, expr: &mut TypedExpr, site: Site) {
        let TypedExprKind::Call(callee, arguments) = &mut expr.kind else {
            return;
        };
        if Self::passes_no_text(callee) {
            return (arguments.iter_mut())
                .for_each(|argument| self.expressions.retype(&mut argument.value));
        }
        let mut passed: Vec<PassedText<'_>> = (arguments.iter_mut())
            .map(|argument| self.passed(argument))
            .collect();
        let dropped = CoercedLayers::of_call(callee, &expr.ty);
        self.call((callee, &mut passed), (site, &mut expr.ty));
        expr.ty = dropped.off(&expr.ty);
        if let Some(view) = self.viewed_twice(callee, arguments) {
            *expr = view;
        }
        self.view_generic_text(expr);
    }

    fn passes_no_text(callee: &TypedExpr) -> bool {
        matches!(callee.kind, TypedExprKind::Leaf(_)) && TextContent(&callee.ty).is_ruled_out()
    }

    pub fn recur(&self, arguments: &mut [TypedArgument]) {
        let repeated = self.bindings.repeated();
        let mut passed: Vec<PassedText<'_>> = (arguments.iter_mut())
            .map(|argument| self.passed(argument))
            .collect();
        self.closures(&mut passed, &repeated.settled);
        self.pass_settled(&mut passed, (&repeated.checked, &repeated.settled));
    }

    fn passed<'a>(&self, argument: &'a mut TypedArgument) -> PassedText<'a> {
        let written = argument.value.ty.clone();
        if !matches!(argument.value.kind, TypedExprKind::Fn(_)) {
            self.expressions.retype(&mut argument.value);
        }
        PassedText::new(argument, written)
    }

    fn viewed_twice(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> Option<TypedExpr> {
        let views_owned_text = match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                self.scope.view_functions.contains(binding)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                (TextTypes::new(self.scope.program).text_views()).view_owned_text(template)
            }
            _ => false,
        };
        let [argument] = arguments else { return None };
        let is_a_view =
            *argument.value.ty.innermost_referent() == Type::Primitive(PrimitiveType::Str);
        (views_owned_text && is_a_view).then(|| Self::innermost_view(&argument.value))
    }

    fn innermost_view(value: &TypedExpr) -> TypedExpr {
        match &value.ty {
            Type::Ref(_, held) if held.is_reference() => Self::innermost_view(&TypedExpr {
                kind: TypedExprKind::Deref(Box::new(value.clone())),
                ty: (**held).clone(),
                span: value.span,
            }),
            _ => value.clone(),
        }
    }

    fn view_generic_text(&self, read: &mut TypedExpr) {
        if let Some(generic) = Self::generic_behind(&read.ty)
            && self.scope.slots.names_text(generic)
            && let Some(row) = (TextTypes::new(self.scope.program).text_views())
                .over_generic_text()
                .viewing_reference_to(&Type::Generic(generic), &read.ty)
        {
            *read = TextViewNode::new(&row).viewing(read.clone());
        }
    }

    fn generic_behind(read: &Type) -> Option<GenericId> {
        match read {
            Type::Generic(generic) => Some(*generic),
            Type::Ref(_, inner) => Self::generic_behind(inner),
            Type::Named(_, arguments) => arguments.iter().find_map(Self::generic_behind),
            _ => None,
        }
    }

    fn call(
        &self,
        (callee, arguments): (&mut TypedExpr, &mut [PassedText<'_>]),
        result: (Site, &mut Type),
    ) {
        if let Some(declared) = self.trait_method_of(callee) {
            let settled = self.trait_method(declared, &callee.ty);
            let checked = std::mem::replace(&mut callee.ty, settled);
            return self.settled_call((checked, &callee.ty), arguments, result.1);
        }
        self.function_call((callee, arguments), result);
    }

    fn function_call(
        &self,
        (callee, arguments): (&mut TypedExpr, &mut [PassedText<'_>]),
        result: (Site, &mut Type),
    ) {
        let inline;
        let (written, decided) = match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                match self.scope.signatures.of_definition(*binding) {
                    Some(signature) => (&signature.written, &signature.decided),
                    None => return self.closures(arguments, &[]),
                }
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                let template = Rc::clone(template);
                InlineRetyping::new(self.scope.program, self.scope.slots).view_query(callee);
                match self.scheme_with_known_text(result.0, (&template, &callee.ty)) {
                    Some(scheme) => {
                        inline = scheme;
                        (&inline.body, &inline.body)
                    }
                    None => {
                        self.closures(arguments, &[]);
                        return InlineRetyping::new(self.scope.program, self.scope.slots)
                            .retype(result, callee, arguments);
                    }
                }
            }
            _ => return self.function_value_call(callee, arguments, result.1),
        };
        let (call, result) = result;
        let retyping = CallRetyping::new(self.scope.slots, (written, decided), self.copies());
        let mut bound = retyping.bind((call, &callee.ty), arguments);
        self.closures(arguments, &retyping.parameters(&bound));
        retyping.bind_closure_views(&mut bound, arguments);
        retyping.retype(bound, (callee, result), arguments);
    }

    fn trait_method_of(&self, callee: &TypedExpr) -> Option<BindingId> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                self.scope.written.trait_method(*binding)
            }
            _ => None,
        }
    }

    fn trait_method(&self, declared: BindingId, checked: &Type) -> Type {
        let mut settled = (self.scope.slots).decided(&SlotOwner::TraitMethod(declared), checked);
        if self.scope.written.has_receiver(declared)
            && let (Type::Function(_, parameters, _), Type::Function(_, checked, _)) =
                (&mut settled, checked)
        {
            parameters[0].clone_from(&checked[0]);
        }
        settled
    }

    fn closures(&self, arguments: &mut [PassedText<'_>], parameters: &[Type]) {
        for (index, argument) in arguments.iter_mut().enumerate() {
            if let Some(closure) = argument.closure_mut() {
                self.closure_given(closure, parameters.get(index));
            }
        }
    }

    fn closure_given(&self, closure: &mut TypedExpr, function: Option<&Type>) {
        if let (TypedExprKind::Fn(lambda), Some(given)) =
            (&closure.kind, function.and_then(Type::parameters))
        {
            let given = (lambda.params.iter().zip(given))
                .map(|(parameter, given)| (parameter.binding, given.clone()));
            self.bindings.give(given);
        }
        self.expressions.retype(closure);
    }

    fn scheme_with_known_text(
        &self,
        call: Site,
        (template, used): (&RustTemplate, &Type),
    ) -> Option<Cow<'c, Scheme>> {
        TextTypes::new(self.scope.program)
            .template_scheme(template, used)
            .filter(|scheme| {
                (scheme.params.iter()).any(|variable| {
                    self.scope
                        .slots
                        .knows(&SlotOwner::Variable(call, variable.id))
                })
            })
    }

    fn function_value_call(
        &self,
        callee: &mut TypedExpr,
        arguments: &mut [PassedText<'_>],
        result: &mut Type,
    ) {
        self.closures(arguments, &[]);
        let checked = callee.ty.clone();
        self.expressions.retype(callee);
        self.settled_call((checked, &callee.ty), arguments, result);
    }

    fn settled_call(
        &self,
        (checked, settled): (Type, &Type),
        arguments: &mut [PassedText<'_>],
        result: &mut Type,
    ) {
        if let Type::Function(_, parameters, declared) = settled {
            self.pass_settled(
                arguments,
                (checked.parameters().unwrap_or_default(), parameters),
            );
            *result = Reinstantiation::default().of(declared, result);
        }
    }

    fn pass_settled(
        &self,
        arguments: &mut [PassedText<'_>],
        (checked, settled): (&[Type], &[Type]),
    ) {
        for (index, (argument, parameter)) in arguments.iter_mut().zip(settled).enumerate() {
            let wanted = (parameter, LayerRemoval::ByDereference);
            argument.pass_to(checked.get(index), wanted, &self.copies());
        }
    }

    fn copies(&self) -> CopyRules<'_> {
        CopyRules::new(
            &self.scope.program.declarations,
            &self.scope.program.generics,
        )
    }
}
