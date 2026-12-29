use super::assembly::Assembly;
use super::assembly_form::AssemblyForm;
use super::sharing_structs::SharingStructs;
use crate::core::{BindingId, FieldLabel};
use crate::emit::generic_callees::GenericCallees;
use crate::emit::item_kind::ItemKind;
use crate::emit::plan::EmitPlan;
use crate::emit::unnamed_type::UnnamedType;
use crate::types::{
    DeclaredHolders, FieldOrder, PassedCall, StoringConstructor, Type, TypedDefinition, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub(in crate::emit) struct Assemblies<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    sharing_structs: &'a SharingStructs,
    holders: DeclaredHolders<'a>,
}

impl<'a> Assemblies<'a> {
    pub(in crate::emit) fn new(program: &'a TypedProgram, callees: &'a GenericCallees<'_>) -> Self {
        Self {
            program,
            plan: callees.plan(),
            sharing_structs: callees.sharing_structs(),
            holders: DeclaredHolders::new(program.declarations.types(), &program.bindings),
        }
    }

    pub(super) fn may_share_functions(&self) -> bool {
        !self.sharing_structs.is_empty()
    }

    pub(super) fn emitted_type(&self, definition: &TypedDefinition) -> Type {
        match self.plan.item(definition.binding).map(|item| item.kind) {
            Some(ItemKind::Function) => UnnamedType::placeholder(),
            _ => definition.scheme.body.clone(),
        }
    }

    pub(super) fn program(&self) -> &'a TypedProgram {
        self.program
    }

    pub(super) fn plan(&self) -> &'a EmitPlan<'a> {
        self.plan
    }

    pub(super) fn of<'e>(&self, value: &'e TypedExpr) -> Option<Assembly<'e>> {
        match &value.kind {
            TypedExprKind::Variant(variant, payloads, order) => {
                self.of_variant(*variant, payloads, order)
            }
            TypedExprKind::Struct(TypedStructExpr::New(owner, fields)) => {
                self.of_fields(*owner, fields)
            }
            _ if matches!(value.ty, Type::Function(..)) => None,
            TypedExprKind::Leaf(leaf) => Some(Assembly {
                result: self.holder_named(leaf)?,
                parts: Vec::new(),
                form: AssemblyForm::Literal,
            }),
            _ => self.of_call(PassedCall::of(value)?),
        }
    }

    fn of_variant<'e>(
        &self,
        variant: BindingId,
        payloads: &'e [TypedExpr],
        order: &FieldOrder,
    ) -> Option<Assembly<'e>> {
        let declared = self.holders.payloads(variant)?;
        let types = (0..payloads.len()).map(|part| declared.types()[order.field_of(part)]);
        let parts = types.cloned().zip(payloads).collect();
        Some(Assembly {
            result: declared.holder(),
            parts,
            form: AssemblyForm::Call,
        })
    }

    fn of_fields<'e>(
        &self,
        owner: BindingId,
        fields: &'e [(FieldLabel, TypedExpr)],
    ) -> Option<Assembly<'e>> {
        let field = |(label, value): &'e (FieldLabel, TypedExpr)| {
            let declared = self.holders.field(owner, label)?;
            Some(((*declared.types().first()?).clone(), value))
        };
        Some(Assembly {
            result: self.holders.fields(owner)?.holder(),
            parts: (fields.iter()).map(field).collect::<Option<_>>()?,
            form: AssemblyForm::Literal,
        })
    }

    fn holder_named(&self, leaf: &TypedLeaf) -> Option<Type> {
        match leaf {
            TypedLeaf::Rust(_) => Some(UnnamedType::placeholder()),
            TypedLeaf::Global(named, _) => match self.holders.payloads(*named) {
                Some(variant) => Some(variant.holder()),
                None => Some(self.plan.definition(*named)?.scheme.body.clone()),
            },
            TypedLeaf::Literal(_) | TypedLeaf::Local(_) => None,
        }
    }

    fn of_call<'e>(&self, call: PassedCall<'e>) -> Option<Assembly<'e>> {
        let Type::Function(_, parameters, result) = self.signature(call.callee)? else {
            return None;
        };
        let arguments = call.arguments.iter().map(|argument| &argument.value);
        let is_template = self.program.templates.borrows.is_template(call.callee);
        Some(Assembly {
            result: result.as_ref().clone(),
            parts: parameters.iter().cloned().zip(arguments).collect(),
            form: if is_template {
                AssemblyForm::TemplateCall
            } else {
                AssemblyForm::Call
            },
        })
    }

    fn signature(&self, callee: &TypedExpr) -> Option<&'a Type> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                Some(&self.plan.definition(*function)?.scheme.body)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                let templates = self.program.templates.borrows.inline();
                Some(&templates.carried_scheme(template)?.body)
            }
            _ => None,
        }
    }

    pub(super) fn builds_shared_fields(&self, value: &TypedExpr) -> bool {
        let owner = match &value.kind {
            TypedExprKind::Struct(TypedStructExpr::New(owner, _)) => Some(*owner),
            TypedExprKind::Call(callee, _) => self.owner_built_by(callee),
            _ => None,
        };
        owner.is_some_and(|owner| self.sharing_structs.contain(owner))
    }

    fn owner_built_by(&self, callee: &TypedExpr) -> Option<BindingId> {
        let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = callee.kind else {
            return None;
        };
        let lambda = self.plan.definition(function)?.value.lambda_value()?;
        Some(StoringConstructor::of(lambda)?.owner())
    }
}
