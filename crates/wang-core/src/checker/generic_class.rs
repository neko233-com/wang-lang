//! Closed, constructor-inferred generic class instances.
use super::{settle_literal, Checker, FnDef, GenericInstance, Res, StructDef};
use crate::ast::{Expr, ExprKind, FnDecl, Stmt, StructDecl, TypeRef, TypeRefKind, UnOp};
use crate::types::{FixedArrayElement, FixedFieldArray, FloatTy, IntTy, UIntTy};
use crate::{Span, Type};
use std::collections::HashMap;

const PREFIX: &str = "$wang-class$";
const CLASS_INSTANCE_LIMIT: usize = 64;

/// Applies to the reserved class name in either a class key or a method key.
pub fn is_generic_class_instance_key(key: &str) -> bool {
    key.split("::").nth(1).is_some_and(|name| name.starts_with(PREFIX))
}

pub(super) fn carries_instance_type(ty: &Type) -> bool {
    use Type::*;
    match ty {
        Struct(key) => is_generic_class_instance_key(key),
        Array(inner) | List(inner) | ReadOnlyList(inner) | Set(inner) | ReadOnlySet(inner)
        | Queue(inner) | Channel(inner) | Rc(inner) | Arc(inner) | Weak(inner)
        | ArenaRef(inner) => carries_instance_type(inner),
        Map(key, value) | ReadOnlyMap(key, value) => {
            carries_instance_type(key) || carries_instance_type(value)
        }
        Fn(params, ret) => carries_instance_type(ret) || params.iter().any(carries_instance_type),
        _ => false,
    }
}

#[derive(Default)]
pub(super) struct ClassSpecialization {
    templates: HashMap<String, ClassTemplate>,
    instances: usize,
}

#[derive(Clone)]
struct ClassTemplate {
    arity: usize,
    // Declaration order drives ConstructorPlan. The slot ordinal, not
    // that order or the call site's spelling, indexes concrete_types.
    fields: Vec<ClassField>,
}

#[derive(Clone, PartialEq, Eq)]
enum ClassFieldKind {
    Param(usize),
    Scalar(Type),
    Nested(Type),
    FixedArray { element: Box<ClassFieldKind>, count: u8 },
}

#[derive(Clone)]
struct ClassField {
    name: String,
    kind: ClassFieldKind,
    readonly: bool,
    getter: Option<FnDecl>,
}

fn field_kind(ty: &TypeRef, params: &[String]) -> Option<ClassFieldKind> {
    let TypeRefKind::Named { module: None, name, args } = &ty.kind else { return None };
    if !args.is_empty() { return None; }
    if let Some(index) = params.iter().position(|param| param == name) {
        return Some(ClassFieldKind::Param(index));
    }
    let scalar = Type::from_name(name)?;
    scalar_slot(&scalar).then_some(ClassFieldKind::Scalar(scalar))
}

fn value_scalar(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Int(IntTy::I32 | IntTy::I64)
            | Type::UInt(UIntTy::U32 | UIntTy::U64)
            | Type::Float(FloatTy::F32)
    )
}

fn value_field_kind(
    ty: &TypeRef,
    params: &[String],
    structs: &HashMap<String, StructDef>,
    module: usize,
) -> Option<ClassFieldKind> {
    match &ty.kind {
        TypeRefKind::Named { module: None, name, args } if args.is_empty() => {
            if let Some(index) = params.iter().position(|param| param == name) {
                return Some(ClassFieldKind::Param(index));
            }
            if let Some(scalar) = Type::from_name(name) {
                return value_scalar(&scalar).then_some(ClassFieldKind::Scalar(scalar));
            }
            let key = format!("m{module}::{name}");
            let def = structs.get(&key)?;
            (def.is_value && def.type_params.is_empty())
                .then_some(ClassFieldKind::Nested(Type::Struct(key)))
        }
        TypeRefKind::FixedArray { element, length, .. } => {
            if !(1..=4).contains(length) { return None; }
            let element = value_field_kind(element, params, structs, module)?;
            matches!(element, ClassFieldKind::Scalar(_) | ClassFieldKind::Nested(_)).then_some(
                ClassFieldKind::FixedArray { element: Box::new(element), count: *length as u8 },
            )
        }
        _ => None,
    }
}

fn fixed_element_type(
    ty: &Type,
    structs: &HashMap<String, StructDef>,
) -> Option<FixedArrayElement> {
    Some(match ty {
        Type::Int(IntTy::I32) => FixedArrayElement::Int32,
        Type::Int(IntTy::I64) => FixedArrayElement::Int64,
        Type::UInt(UIntTy::U32) => FixedArrayElement::UInt32,
        Type::UInt(UIntTy::U64) => FixedArrayElement::UInt64,
        Type::Float(FloatTy::F32) => FixedArrayElement::Float32,
        Type::Struct(key) if structs.get(key).is_some_and(|def| def.is_value && def.type_params.is_empty()) =>
            FixedArrayElement::Record(key.clone()),
        _ => return None,
    })
}

fn concrete_kind_type(
    kind: &ClassFieldKind,
    concrete: &[Type],
    structs: &HashMap<String, StructDef>,
) -> Option<Type> {
    Some(match kind {
        ClassFieldKind::Param(index) => concrete.get(*index)?.clone(),
        ClassFieldKind::Scalar(ty) | ClassFieldKind::Nested(ty) => ty.clone(),
        ClassFieldKind::FixedArray { element, count } => {
            let element = concrete_kind_type(element, concrete, structs)?;
            let element = fixed_element_type(&element, structs)?;
            Type::FixedFieldArray(FixedFieldArray::new(element, i64::from(*count))?)
        }
    })
}

fn prove_template(
    decl: &StructDecl,
    structs: &HashMap<String, StructDef>,
    module: usize,
) -> Option<ClassTemplate> {
    let arity = decl.type_params.len();
    if !(1..=2).contains(&arity) || decl.fields.len() < arity
        || decl.fields.len() > 4
        || (!decl.is_value && decl.methods.len() > decl.fields.len())
        || (decl.is_value && (!decl.methods.is_empty() || !decl.annotations.is_empty()))
        || !decl.implements.is_empty()
    {
        return None;
    }
    // `@ThreadSafe` is the only member-admitted annotation on an inferred
    // generic class; the capture-safety pass re-checks each concrete instance.
    if decl.annotations.iter().any(|a| a.name != super::task_capture_safety::THREAD_SAFE_ANNOTATION) {
        return None;
    }
    let mut fields: Vec<ClassField> = Vec::with_capacity(arity);
    for field in &decl.fields {
        let kind = if decl.is_value {
            value_field_kind(&field.ty, &decl.type_params, structs, module)?
        } else {
            field_kind(&field.ty, &decl.type_params)?
        };
        if !field.annotations.is_empty()
            || fields.iter().any(|prior| prior.name == field.name)
        {
            return None;
        }
        fields.push(ClassField { name: field.name.clone(), kind, readonly: field.readonly, getter: None });
    }
    if !(0..arity).all(|ordinal| fields.iter().any(|field| field.kind == ClassFieldKind::Param(ordinal))) {
        return None;
    }
    for method in &decl.methods {
        if method.is_async || !method.type_params.is_empty() || !method.params.is_empty()
            || !method.annotations.is_empty()
            || fields.iter().any(|field| field.getter.as_ref().is_some_and(|g| g.name == method.name))
        {
            return None;
        }
        // Prove the symbolic return slot before inference. Even if K and V
        // happen to be int32 at this call, a V getter cannot return a K field.
        let kind = field_kind(method.ret.as_ref()?, &decl.type_params)?;
        let [Stmt::Return { value: Some(value), .. }] = method.body.as_ref()?.stmts.as_slice() else {
            return None;
        };
        let ExprKind::Field { base, name } = &value.kind else { return None };
        if !matches!(&base.kind, ExprKind::Ident(id) if id == "self") {
            return None;
        }
        let field = fields.iter_mut()
            .find(|field| field.name == *name && field.kind == kind)?;
        if field.getter.is_some() {
            return None;
        }
        field.getter = Some(method.clone());
    }
    Some(ClassTemplate { arity, fields })
}

fn scalar_slot(ty: &Type) -> bool {
    matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_) | Type::Str)
}

/// Recursive generic declarations (a generic class field that references the
/// declaring class itself, directly or through an array/container spelling)
/// are outside the closed specialization shape. Reject them explicitly
/// instead of leaving an unproven phantom template that later erases.
fn references_self(decl: &StructDecl) -> bool {
    fn scans(ty: &TypeRef, name: &str) -> bool {
        match &ty.kind {
            TypeRefKind::Named { module, name: n, args } => {
                (module.is_none() && n == name) || args.iter().any(|arg| scans(arg, name))
            }
            TypeRefKind::Function { params, ret, .. } => params.iter().any(|p| scans(p, name)) || scans(ret, name),
            TypeRefKind::Array(inner) => scans(inner, name),
            TypeRefKind::FixedArray { element, .. } => scans(element, name),
        }
    }
    decl.fields.iter().any(|field| scans(&field.ty, &decl.name))
}

fn bare_integer_literal(mut value: &Expr) -> bool {
    while let ExprKind::Unary { op: UnOp::Neg, expr } = &value.kind {
        value = expr.as_ref();
    }
    matches!(&value.kind, ExprKind::Int(_) | ExprKind::WideInt(_))
}

fn append_instance_argument(name: &mut String, ty: &Type) {
    name.push('$');
    let key = ty.key();
    if matches!(ty, Type::Struct(_)) {
        use std::fmt::Write as _;
        // A scalar never starts with this reserved marker. Encode the full
        // canonical key, including the child's nominal owner, without exposing
        // another `::` method separator or a `$` argument separator.
        name.push_str("ref_");
        for byte in key.bytes() {
            write!(name, "{byte:02x}").expect("write to String");
        }
    } else if matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_) | Type::Str) {
        name.push_str(&key);
    } else {
        use std::fmt::Write as _;
        name.push_str("val_");
        for byte in key.bytes() {
            write!(name, "{byte:02x}").expect("write to String");
        }
    }
}

impl Checker {
    /// The prefilled declaration is metadata only; no erased methods enter
    /// the checked function table, even when an unproven class is unused.
    pub(super) fn register_generic_class(&mut self, key: &str, decl: &StructDecl) {
        let module = self.structs[key].module;
        let diagnostics = crate::effects::unexecutable_class_member_contracts(&self.file(module), decl);
        self.diagnostics.extend(diagnostics);
        for method in &decl.methods {
            if let Some(marker) = method.annotations.iter().find(|annotation| annotation.name == "Specialize") {
                self.error_code(module, marker.span, "E_GENERIC_DECL",
                    "@Specialize requires a non-generic receiver; inferred generic classes only support direct getters");
            }
        }
        if references_self(decl) {
            self.error_code(module, decl.span, "E_GENERIC_CLASS_DECL",
                "recursive generic classes are not supported: a generic class field cannot reference the declaring class");
            return;
        }
        let Some(template) = prove_template(decl, &self.structs, module) else {
            if decl.is_value {
                self.error_code(module, decl.span, "E_GENERIC_CLASS_DECL",
                    "generic value struct requires 1 to 4 fields using every parameter, with fields of int32/int64/uint32/uint64/float32, a nested non-generic value struct or a fixed array of those, without methods, interfaces or annotations");
            }
            return;
        };
        let fields: Vec<_> = template.fields.iter().map(|field| (
            field.name.clone(),
            match &field.kind {
                ClassFieldKind::Param(ordinal) =>
                    Type::GenericSlot { declaration: key.to_owned(), ordinal: *ordinal },
                kind => concrete_kind_type(kind, &[], &self.structs).unwrap_or(Type::Error),
            },
            Vec::new(),
        )).collect();
        let def = self.structs.get_mut(key).expect("prefilled generic class");
        def.fields = fields;
        def.readonly_fields = template.fields.iter()
            .filter(|field| field.readonly)
            .map(|field| field.name.clone()).collect();
        self.class_specialization.templates.insert(key.to_owned(), template);
    }

    fn visible_generic_class_key(
        &self, module: usize, qualifier: Option<&str>, name: &str,
    ) -> Option<String> {
        let owner = qualifier.map_or(Some(module), |alias| self.modules[module].aliases.get(alias).copied())?;
        let key = format!("m{owner}::{name}");
        let def = self.structs.get(&key)?;
        (!def.type_params.is_empty() && (owner == module || def.is_pub)).then_some(key)
    }

    pub(super) fn generic_class_type_reference(
        &mut self, module: usize, qualifier: Option<&str>, name: &str, span: Span,
    ) -> Option<Type> {
        self.visible_generic_class_key(module, qualifier, name)?;
        self.error_code(module, span, "E_GENERIC_CLASS_TARGET",
            "generic class types are not supported here; use direct construction or an exact readonly local annotation");
        Some(Type::Error)
    }

    fn local_annotation_template<'a>(
        &self, annotation: &'a TypeRef,
    ) -> Option<(String, &'a [TypeRef])> {
        let TypeRefKind::Named { module, name, args } = &annotation.kind else { return None };
        if args.is_empty() {
            return None;
        }
        let key = self.visible_generic_class_key(self.current_module, module.as_deref(), name)?;
        self.class_specialization.templates.contains_key(&key).then_some((key, args.as_slice()))
    }

    pub(super) fn is_readonly_generic_local_annotation(&self, annotation: &TypeRef) -> bool {
        self.local_annotation_template(annotation).is_some()
    }

    /// Exact visible non-generic value record named by a type argument.
    /// The final shared layout check still proves POD, size and alignment.
    fn visible_value_record_argument(&self, arg: &TypeRef) -> Option<Type> {
        let TypeRefKind::Named { module: qualifier, name, args } = &arg.kind else { return None; };
        if !args.is_empty() || (qualifier.is_none() && Type::from_name(name).is_some()) { return None; }
        let module = self.current_module;
        let owner = qualifier.as_ref().map_or(Some(module), |alias| self.modules[module].aliases.get(alias).copied())?;
        let key = format!("m{owner}::{name}");
        let def = self.structs.get(&key)?;
        (def.is_value && def.type_params.is_empty() && def.generic_instance.is_none()
            && (owner == module || def.is_pub)).then_some(Type::Struct(key))
    }

    fn matches_readonly_generic_local(
        &self, annotation: &TypeRef, actual: &Type, permit_child: bool,
    ) -> bool {
        let Some((template, written)) = self.local_annotation_template(annotation) else { return false };
        let Type::Struct(key) = actual else { return false };
        let Some(def) = self.structs.get(key) else { return false };
        let Some(origin) = &def.generic_instance else { return false };
        if def.is_pub || !def.type_params.is_empty()
            || origin.template != template || !(1..=2).contains(&written.len())
            || written.len() != origin.concrete_types.len()
        {
            return false;
        }
        written.iter().zip(&origin.concrete_types).all(|(arg, ty)| {
            if scalar_slot(ty) {
                // The same primitive table used by ordinary type resolution;
                // a visible generic declaration with that spelling still wins.
                let TypeRefKind::Named { module: None, name, args } = &arg.kind else { return false };
                args.is_empty()
                    && self.visible_generic_class_key(self.current_module, None, name).is_none()
                    && Type::from_name(name).as_ref() == Some(ty)
            } else if def.is_value {
                // A named POD argument asserts the already checked nominal
                // record; same display names in different modules differ.
                self.visible_value_record_argument(arg).as_ref() == Some(ty)
            } else {
                permit_child && self.is_scalar_class_reference(ty)
                    && self.matches_readonly_generic_local(arg, ty, false)
            }
        })
    }

    pub(super) fn check_readonly_generic_local(
        &mut self, annotation: &TypeRef, initializer: &Expr,
    ) -> Type {
        // The annotation is only an assertion; it cannot choose a type for
        // the expression or materialize a class instance on its own.
        let actual = self.check_expr(initializer, None);
        if actual.is_error() || self.matches_readonly_generic_local(annotation, &actual, true) {
            actual
        } else {
            self.error_code(self.current_module, annotation.span, "E_GENERIC_CLASS_ANNOTATION",
                "readonly generic annotation must match the checked initializer's qualified class and ordered type arguments");
            Type::Error
        }
    }

    pub(super) fn reject_generic_class_use(&mut self, span: Span, reason: &str) -> Type {
        self.error_code(self.current_module, span, "E_GENERIC_CLASS_TARGET", reason);
        Type::Error
    }

    fn is_scalar_class_reference(&self, ty: &Type) -> bool {
        let Type::Struct(key) = ty else { return false };
        let Some(def) = self.structs.get(key) else { return false };
        let Some(origin) = &def.generic_instance else { return false };
        // Trust the checked instantiated declaration, not its display name
        // or object carrier. A nested instance cannot itself be embedded.
        !def.is_value && !def.is_pub && def.type_params.is_empty()
            && self.class_specialization.templates.get(&origin.template).is_some_and(|template| {
                template.arity == origin.concrete_types.len()
                    && origin.concrete_types.iter().all(scalar_slot)
            })
    }

    fn explicit_constructor_tuple(
        &mut self, span: Span, args: &[TypeRef], arity: usize, value_struct: bool,
    ) -> Option<Vec<Type>> {
        let module = self.current_module;
        if args.len() != arity {
            self.error_code(module, span, "E_GENERIC_CLASS_ARGS",
                format!("expected {arity} explicit class type argument(s), found {}", args.len()));
            return None;
        }
        let mut tuple = Vec::with_capacity(arity);
        for arg in args {
            // A value struct may select an already visible non-generic record
            // as its exact slot. No argument authorizes materializing a nested
            // generic specialization or changing the checked layout cap.
            if let TypeRefKind::Named { module: qualifier, args, .. } = &arg.kind {
                if args.is_empty() && (qualifier.is_none() || value_struct) {
                    let ty = self.resolve_type(arg, module);
                    if ty.is_error() { return None; }
                    let admitted = if value_struct {
                        value_scalar(&ty) || self.visible_value_record_argument(arg).as_ref() == Some(&ty)
                    } else {
                        scalar_slot(&ty)
                    };
                    if admitted {
                        tuple.push(ty);
                        continue;
                    }
                }
            }
            let message = if value_struct {
                "explicit generic value struct type arguments must be int32, int64, uint32, uint64, float32 or a visible non-generic value record"
            } else {
                "an explicit class type argument must be a concrete bool, integer, float or string type"
            };
            self.error_code(module, arg.span, "E_GENERIC_CLASS_ARGS", message);
            return None;
        }
        Some(tuple)
    }

    pub(super) fn check_generic_class_constructor(
        &mut self, key: &str, whole: &Expr, type_args: &[TypeRef], fields: &[(String, Expr)],
    ) -> Type {
        if self.in_global_init || self.async_depth > 0 || !self.generic_params.is_empty() {
            return self.reject_generic_class_use(whole.span,
                "inferred generic classes require a concrete synchronous local context");
        }
        let Some(template) = self.class_specialization.templates.get(key).cloned() else {
            self.error_code(self.current_module, whole.span, "E_GENERIC_CLASS_DECL",
                "generic class inference requires one or two distinct parameters and one or more fields using every parameter, each with at most one direct getter");
            return Type::Error;
        };
        if fields.len() != template.fields.len() {
            self.error_code(self.current_module, whole.span, "E_GENERIC_CLASS_INFERENCE",
                "generic class construction requires each declared field exactly once");
            return Type::Error;
        }
        let is_value_struct = self.structs.get(key).is_some_and(|def| def.is_value);
        let requested = if type_args.is_empty() {
            None
        } else {
            let Some(tuple) = self.explicit_constructor_tuple(whole.span, type_args, template.arity, is_value_struct)
            else { return Type::Error };
            Some(tuple)
        };
        let mut inferred: Vec<Option<Type>> = vec![None; template.arity];
        let mut seen = vec![false; template.fields.len()];
        for (name, value) in fields {
            let Some(index) = template.fields.iter().position(|field| &field.name == name) else {
                self.error_code(self.current_module, value.span, "E_GENERIC_CLASS_INFERENCE",
                    format!("unknown generic class field `{name}`"));
                return Type::Error;
            };
            let field = &template.fields[index];
            if seen[index] {
                self.error_code(self.current_module, value.span, "E_GENERIC_CLASS_INFERENCE",
                    format!("generic class field `{name}` is initialized more than once"));
                return Type::Error;
            }
            seen[index] = true;
            if !matches!(field.kind, ClassFieldKind::Param(_)) {
                let Some(expected) = concrete_kind_type(&field.kind, &[], &self.structs) else {
                    self.error_code(self.current_module, value.span, "E_GENERIC_CLASS_INFERENCE",
                        format!("generic class field `{name}` has no concrete layout type"));
                    return Type::Error;
                };
                if let Type::FixedFieldArray(shape) = &expected {
                    self.initialize_fixed_field(value, shape.clone());
                    continue;
                }
                let numeric_literal = (matches!(expected, Type::Int(_) | Type::UInt(_))
                    && bare_integer_literal(value))
                    || (matches!(expected, Type::Float(_))
                        && matches!(value.kind, ExprKind::Float(_)));
                let literal_context = numeric_literal.then_some(&expected);
                let actual = self.check_expr(value, literal_context);
                if actual.is_error() {
                    return Type::Error;
                }
                if !self.assignable_to(&actual, &expected) {
                    self.error_code(self.current_module, value.span, "E_GENERIC_CLASS_INFERENCE",
                        format!("generic class field `{name}` requires `{expected}`, found `{actual}`"));
                    return Type::Error;
                }
                continue;
            }
            let ClassFieldKind::Param(ordinal) = &field.kind else { unreachable!() };
            let ordinal = *ordinal;
            let required = requested.as_ref().map(|tuple| &tuple[ordinal]);
            // Only a bare integer literal has no independently chosen width.
            // Ordinary literal checking decides the value/range; a written
            // tuple cannot convert a typed binding, expression, or float.
            let literal_context = required.filter(|ty| matches!(ty, Type::Int(_) | Type::UInt(_))
                && bare_integer_literal(value));
            let actual = self.check_expr(value, literal_context);
            if actual.is_error() {
                return Type::Error;
            }
            let concrete = settle_literal(actual.clone());
            let is_value_struct = self.structs.get(key).is_some_and(|def| def.is_value);
            let concrete_ok = if is_value_struct {
                value_scalar(&concrete)
                    || matches!(&concrete, Type::Struct(child) if self.structs.get(child)
                        .is_some_and(|def| def.is_value && def.type_params.is_empty()))
            } else {
                scalar_slot(&concrete) || self.is_scalar_class_reference(&concrete)
            };
            if !concrete_ok {
                let message = if is_value_struct {
                    "generic value struct fields require int32, int64, uint32, uint64, float32 or a nested non-generic value struct"
                } else if matches!(concrete, Type::Struct(_)) {
                    "generic class reference field requires a closed scalar-only inferred readonly class instance"
                } else {
                    "generic class field must determine an exact concrete bool, integer, float or string type"
                };
                self.error_code(self.current_module, value.span, "E_GENERIC_CLASS_INFERENCE", message);
                return Type::Error;
            }
            if let Some(required) = required {
                if required != &concrete {
                    self.error_code(self.current_module, value.span, "E_GENERIC_CLASS_ARGS",
                        format!("field `{name}` has independently checked type `{concrete}`, expected explicit type `{required}`"));
                    return Type::Error;
                }
            }
            if actual != concrete && self.coerce(value, actual, &concrete).is_error() {
                return Type::Error;
            }
            if let Some(previous) = &inferred[ordinal] {
                if previous != &concrete {
                    self.error_code(self.current_module, value.span, "E_GENERIC_CLASS_INFERENCE",
                        format!("generic class fields sharing one type parameter infer `{previous}` and `{concrete}`"));
                    return Type::Error;
                }
            } else {
                inferred[ordinal] = Some(concrete);
            }
        }
        // Repeated parameter fields share one concrete slot. Preserve
        // existing scalar key bytes; append each parameter in declaration order.
        let concrete_types: Vec<_> = inferred.into_iter()
            .map(|ty| ty.expect("verified generic class slot has a named initializer")).collect();
        let def = &self.structs[key];
        let mut name = format!("{PREFIX}{}", def.name);
        for ty in &concrete_types {
            append_instance_argument(&mut name, ty);
        }
        let concrete_key = format!("m{}::{name}", def.module);
        if !self.structs.contains_key(&concrete_key) {
            if self.class_specialization.instances >= CLASS_INSTANCE_LIMIT {
                self.error_code(self.current_module, whole.span, "E_GENERIC_CLASS_BUDGET",
                    format!("checked generic class construction is limited to {CLASS_INSTANCE_LIMIT} distinct instances"));
                return Type::Error;
            }
            self.class_specialization.instances += 1;
            let mut instance = def.clone();
            instance.key = concrete_key.clone();
            instance.type_params.clear();
            instance.is_pub = false;
            for ((_, ty, _), field) in instance.fields.iter_mut().zip(&template.fields) {
                *ty = concrete_kind_type(&field.kind, &concrete_types, &self.structs)
                    .expect("checked concrete generic field type");
            }
            instance.generic_instance = Some(GenericInstance {
                template: key.to_owned(),
                concrete_types: concrete_types.clone(),
            });
            let module = instance.module;
            self.structs.insert(concrete_key.clone(), instance);
            for field in template.fields {
                let Some(getter) = field.getter else { continue };
                let getter_key = format!("{concrete_key}::{}", getter.name);
                let mut body = getter.body.expect("proven getter");
                let mut next = self.types.len() as crate::ast::ExprId;
                crate::ast::renumber_block(&mut body, &mut next);
                self.types.resize(next as usize, Type::Void);
                self.resolutions.resize(next as usize, Res::None);
                self.functions.insert(getter_key.clone(), FnDef {
                    key: getter_key.clone(),
                    module,
                    name: format!("{name}.{}", getter.name),
                    type_params: Vec::new(),
                    params: Vec::new(),
                    take_params: Default::default(),
                    mutable_params: Default::default(),
                    generic_instance: Some(GenericInstance {
                        template: format!("{key}::{}", getter.name),
                        concrete_types: concrete_types.clone(),
                    }),
                    ret: concrete_kind_type(&field.kind, &concrete_types, &self.structs)
                        .expect("checked concrete generic getter type"),
                    body: Some(body),
                    statements: Default::default(),
                    annotations: Vec::new(),
                    span: getter.span,
                    is_pub: getter.is_pub,
                    is_extern: false,
                    is_async: false,
                    dll: None,
                });
                self.scalar_specialization.pending.push_back(getter_key);
            }
        }
        self.set_res(whole.id, Res::StructCtor { key: concrete_key.clone() });
        Type::Struct(concrete_key)
    }
}
