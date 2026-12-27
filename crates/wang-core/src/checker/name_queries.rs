//! Compile-time queries resolve against checked declarations. Before any IR,
//! effects or ownership pass, the entire expression becomes a string literal.
//! In particular, an index, allocation or call inside typeof never executes.
use super::*;

pub(super) struct AnnotationQuery {
    module: usize,
    operator: String,
    callback: Option<CallbackRole>,
    owner: Option<String>,
    path: Vec<String>,
    span: Span,
}

// Keep the existing four literal kinds in checked annotation metadata. Stage
// validation until every declaration is known, including later classes and
// references from directly imported modules. Never reparse source strings.
pub(super) fn prepare_annotations(modules: &mut [ModuleUnit]) -> Result<Vec<AnnotationQuery>, Vec<Diagnostic>> {
    let mut errors = Vec::new();
    let mut pending = Vec::new();
    for unit in modules {
        let module = unit.id;
        let mut prepare = |owner: Option<&str>, annotations: &mut [Annotation]| {
            for annotation in annotations {
                if annotation.name.starts_with("Editor.") {
                    let args = annotation.args.as_slice();
                    let name = annotation.name.as_str();
                    let mut keys = std::collections::BTreeSet::new();
                    let invalid_shape = match name {
                        "Editor.ShowIf" | "Editor.EnableIf" => !matches!(args,
                            [AnnoArg::Pos(_)] | [AnnoArg::Pos(_), AnnoArg::Pos(_)]),
                        "Editor.OnValueChanged" => !matches!(args, [AnnoArg::Pos(_)]),
                        "Editor.HideIf" | "Editor.DisableIf" => true,
                        "Editor.Host" | "Editor.Only" => !args.is_empty(),
                        _ => false,
                    };
                    if invalid_shape || args.iter().any(|arg| match arg {
                        AnnoArg::Named(k, _) => !keys.insert(k) || match k.as_str() {
                            "onClick" => name != "Editor.Button",
                            "callback" | "onChange" | "predicate" | "condition" | "method" => true,
                            _ => false,
                        },
                        _ => false,
                    }) {
                        errors.push(Diagnostic::error_code(
                            Some(unit.source.clone()), annotation.span, "E_ANNOTATION_CALLBACK",
                            format!("invalid @{name} arguments: use @Editor.Button(onClick=Handler), @Editor.OnValueChanged(Handler) or a positional @Editor.ShowIf / @Editor.EnableIf target")
                        ));
                        continue;
                    }
                }
                for (index, arg) in annotation.args.iter_mut().enumerate() {
                    let (key, value) = match arg {
                        AnnoArg::Pos(value) => (None, value),
                        AnnoArg::Named(key, value) => (Some(key.as_str()), value),
                    };
                    let role = callback_role(&annotation.name, key, index == 0);
                    if role.is_some() && !matches!(value, AnnoValue::FunctionRef { .. })
                        && !matches!(value, AnnoValue::Query { operator, .. } if operator == "nameof")
                    {
                        errors.push(Diagnostic::error_code(
                            Some(unit.source.clone()), annotation.span, "E_ANNOTATION_CALLBACK",
                            format!("@{} requires a declaration reference, not a string or evaluated value",annotation.name)
                        ));
                        continue;
                    }
                    if let AnnoValue::FunctionRef { path, span } = value {
                        let text = path.join(".");
                        pending.push(AnnotationQuery {
                            module,
                            owner: owner.map(str::to_owned),
                            operator: "reference".into(),
                            callback: Some(role.unwrap_or(CallbackRole::Custom)),
                            path: std::mem::take(path),
                            span: *span,
                        });
                        *value = AnnoValue::Str(text);
                        continue;
                    }
                    let AnnoValue::Query {
                        operator,
                        path,
                        span,
                    } = value
                    else {
                        continue;
                    };
                    let mut text = path.last().cloned().unwrap_or_default();
                    if operator == "typeof" && path.len() == 1 {
                        if let Some(ty) = Type::from_name(&text) {
                            text = ty.to_string();
                        }
                    }
                    pending.push(AnnotationQuery {
                        module,
                        callback: if operator == "nameof" { role } else { None },
                        owner: owner.map(str::to_owned),
                        operator: std::mem::take(operator),
                        path: std::mem::take(path),
                        span: *span,
                    });
                    *value = AnnoValue::Str(text);
                }
            }
        };
        for item in &mut unit.ast.items {
            match item {
                Item::Import(_) => {}
                Item::Fn(f) => prepare(None, &mut f.annotations),
                Item::Global(g) => prepare(None, &mut g.annotations),
                Item::Struct(s) => {
                    prepare(Some(&s.name), &mut s.annotations);
                    for field in &mut s.fields {
                        prepare(Some(&s.name), &mut field.annotations);
                    }
                    let owner = &s.name;
                    for method in s.methods.iter_mut().chain(&mut s.associated) {
                        prepare(Some(owner), &mut method.annotations);
                    }
                }
                Item::Enum(e) => {
                    prepare(None, &mut e.annotations);
                    for variant in &mut e.variants {
                        prepare(None, &mut variant.annotations);
                    }
                }
                Item::Interface(i) => {
                    prepare(Some(&i.name), &mut i.annotations);
                    let owner = &i.name;
                    for method in &mut i.methods {
                        prepare(Some(owner), &mut method.annotations);
                    }
                }
            }
        }
    }
    if errors.is_empty() { Ok(pending) } else { Err(errors) }
}

fn signature(f: &FnDef) -> Type {
    Type::Fn(
        f.params.iter().map(|(_, ty)| ty.clone()).collect(),
        Box::new(f.ret.clone()),
    )
}

impl Checker {
    pub(super) fn validate_annotation_queries(&mut self, pending: Vec<AnnotationQuery>) {
        for query in pending {
            let names: Vec<_> = query.path.iter().map(String::as_str).collect();
            if let Some(role) = query.callback {
                if let Err(reason) = self.check_callback_target(
                    query.module,
                    query.owner.as_deref(),
                    &names,
                    role,
                    query.operator == "nameof",
                ) {
                    self.error_code(
                        query.module,
                        query.span,
                        "E_ANNOTATION_CALLBACK",
                        format!("invalid callback {}: {reason}", names.join(".")),
                    );
                }
                continue;
            }
            let ty_only = query.operator == "typeof";
            if let Err(reason) = self.query_path(query.module, &names, false, ty_only) {
                self.error_code(
                    query.module,
                    query.span,
                    "E_NAME_QUERY",
                    format!("invalid {}({}): {reason}", query.operator, names.join(".")),
                );
            }
        }
    }

    fn check_callback_target(
        &self,
        from: usize,
        enclosing: Option<&str>,
        names: &[&str],
        role: CallbackRole,
        via_nameof: bool,
    ) -> Result<(), String> {
        let (owner, decl) = match names {
            [alias, rest @ ..]
                if !rest.is_empty() && self.modules[from].aliases.contains_key(*alias) =>
            {
                (self.modules[from].aliases[*alias], rest)
            }
            _ => (from, names),
        };
        let implicit = owner == from && decl.len() == 1;
        let (class, member) = match decl {
            [member] => (if implicit { enclosing } else { None }, *member),
            [class, member] => (Some(*class), *member),
            _ => return Err("expected a free function or a type-qualified method".into()),
        };
        let mut target = None;
        if let Some(class) = class {
            let key = format!("m{owner}::{class}");
            if let Some(def) = self.structs.get(&key) {
                if owner != from && !def.is_pub {
                    return Err(format!("type {class} is private"));
                }
                if role == CallbackRole::Condition
                    && (implicit || via_nameof)
                    && def.field_type(member).is_some()
                {
                    return Ok(());
                }
                target = self.functions.get(&format!("{key}::{member}"));
            }
        }
        if target.is_none() && decl.len() == 1 {
            target = self.functions.get(&format!("m{owner}::{member}"));
        }
        let Some(f) = target else {
            return Err("no matching function or method".into());
        };
        if owner != from && !f.is_pub {
            return Err("callback is private".into());
        }
        if f.is_extern
            || f.is_async
            || !f.type_params.is_empty()
            || !f.mutable_params.is_empty()
            || !f.take_params.is_empty()
        {
            return Err(
                "expected a synchronous, non-generic Wang function with ordinary parameters".into(),
            );
        }
        match role {
            CallbackRole::Condition if !f.params.is_empty() || f.ret != Type::Bool => {
                Err("condition requires a zero-argument bool function".into())
            }
            CallbackRole::Action if f.params.len() > 1 => {
                Err("action accepts at most one argument".into())
            }
            _ => Ok(()),
        }
    }

    fn query_member(&self, from: usize, ty: &Type, name: &str) -> Result<Type, String> {
        if let Type::Struct(key) = ty {
            if let Some(field) = self.lookup_struct(key).and_then(|s| s.field_type(name)) {
                return Ok(field.clone());
            }
            if let Some(f) = self.functions.get(&format!("{key}::{name}")) {
                if f.module != from && !f.is_pub {
                    return Err(format!("method {name} is private"));
                }
                return Ok(signature(f));
            }
            if let Some(f) = self.interfaces.get(key).and_then(|i| i.method(name)) {
                return Ok(signature(f));
            }
        }
        if let Type::Enum(key) | Type::PayloadEnum(key) = ty {
            if self
                .enums
                .get(key)
                .is_some_and(|e| e.variant(name).is_some())
            {
                return Ok(ty.clone());
            }
        }
        Err(format!("type {ty} has no member {name}"))
    }

    fn query_path(
        &self,
        from: usize,
        path: &[&str],
        locals: bool,
        ty_only: bool,
    ) -> Result<Type, String> {
        let Some((&name, tail)) = path.split_first() else {
            return Err("expected a declaration".into());
        };
        let local = locals.then(|| self.lookup_local(name)).flatten();
        let (owner, name, tail) = match (local, self.modules[from].aliases.get(name), tail) {
            (None, Some(&owner), [member, rest @ ..]) => (owner, *member, rest),
            _ => (from, name, tail),
        };
        let key = format!("m{owner}::{name}");
        let mut ty = if let Some(local) = local {
            local.ty.clone()
        } else if let Some(ty) = (owner == from).then(|| Type::from_name(name)).flatten() {
            ty
        } else if let Some(public) = self
            .structs
            .get(&key)
            .map(|s| s.is_pub)
            .or_else(|| self.interfaces.get(&key).map(|i| i.is_pub))
        {
            if owner != from && !public {
                return Err(format!("type {name} is private"));
            }
            Type::Struct(key)
        } else if let Some(e) = self.enums.get(&key) {
            if owner != from && !e.is_pub {
                return Err(format!("enum {name} is private"));
            }
            e.declared_type()
        } else if ty_only {
            return Err(format!("unknown type {name}"));
        } else if let Some(g) = self.globals.get(&key) {
            if owner != from && !g.is_pub {
                return Err(format!("global {name} is private"));
            }
            g.ty.clone()
        } else if let Some(f) = self.functions.get(&key) {
            if owner != from && !f.is_pub {
                return Err(format!("function {name} is private"));
            }
            signature(f)
        } else {
            return Err(format!("unknown declaration {name}"));
        };
        if ty_only && !tail.is_empty() {
            return Err("typeof in an annotation expects a type name".into());
        }
        for member in tail {
            ty = self.query_member(from, &ty, member)?;
        }
        Ok(ty)
    }

    pub(super) fn check_name_query(&mut self, call: &Expr, op: &str, args: &[Expr]) -> Type {
        let module = self.current_module;
        let [operand] = args else {
            self.error_code(
                module,
                call.span,
                "E_NAME_QUERY",
                format!("{op} expects exactly one operand"),
            );
            return Type::Error;
        };
        let mut current = operand;
        let mut path = Vec::new();
        while let ExprKind::Field { base, name } = &current.kind {
            path.push(name.as_str());
            current = base;
        }
        let ident = if let ExprKind::Ident(name) = &current.kind {
            path.push(name.as_str());
            true
        } else {
            false
        };
        if op == "nameof" && path.is_empty() {
            self.error_code(
                module,
                operand.span,
                "E_NAME_QUERY",
                "nameof expects a declaration or named member",
            );
            return Type::Error;
        }
        path.reverse();
        let resolution = if ident {
            self.query_path(module, &path, true, false)
        } else {
            let base = self.check_expr(current, None);
            if base.is_error() {
                return Type::Error;
            }
            path.iter()
                .try_fold(base, |ty, name| self.query_member(module, &ty, name))
        };
        let text = match resolution {
            Err(message) => {
                self.error_code(module, operand.span, "E_NAME_QUERY", message);
                return Type::Error;
            }
            Ok(_) if op == "nameof" => path.last().unwrap().to_string(),
            Ok(Type::Enum(key) | Type::PayloadEnum(key)) => {
                key.rsplit("::").next().unwrap_or(&key).to_owned()
            }
            Ok(Type::Error | Type::TypeParam | Type::GenericSlot { .. }) => {
                self.error_code(
                    module,
                    operand.span,
                    "E_NAME_QUERY",
                    "typeof requires a known static type",
                );
                return Type::Error;
            }
            Ok(ty) => settle_literal(ty).display_name(),
        };
        self.name_queries.insert(call.id, text);
        Type::Str
    }

    pub(super) fn query_literal(&self, arg: &Expr) -> Option<String> {
        self.name_queries
            .get(&arg.id)
            .cloned()
            .or_else(|| crate::reflection::literal(arg))
    }

    pub(super) fn fold_name_queries(&mut self) {
        if self.name_queries.is_empty() {
            return;
        }
        let values = &self.name_queries;
        let mut fold = |expr: &mut Expr| {
            if let Some(text) = values.get(&expr.id) {
                expr.kind = ExprKind::Str(vec![StrSeg::Text(text.clone())]);
            }
        };
        for f in self.functions.values_mut() {
            if let Some(body) = &mut f.body {
                visit_block_mut(body, &mut fold);
            }
        }
        for g in self.globals.values_mut() {
            if let Some(init) = &mut g.init {
                visit_expr_mut(init, &mut fold);
            }
        }
    }
}
