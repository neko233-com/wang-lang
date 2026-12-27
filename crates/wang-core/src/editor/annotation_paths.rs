//! Declaration references in attributes and name queries. Use the parser's
//! operand spans and the caller's local symbol tables, without opening imports.
use super::*;

impl Builder {
    pub(super) fn annotation_references(&mut self, item: &Item) {
        match item {
            Item::Import(_) => {}
            Item::Fn(f) => self.annotations(&f.annotations, None),
            Item::Global(g) => self.annotations(&g.annotations, None),
            Item::Struct(c) => {
                let owner = Some(c.name.as_str());
                self.annotations(&c.annotations, owner);
                for field in &c.fields {
                    self.annotations(&field.annotations, owner);
                }
                for method in c.methods.iter().chain(&c.associated) {
                    self.annotations(&method.annotations, owner);
                }
            }
            Item::Interface(i) => {
                let owner = Some(i.name.as_str());
                self.annotations(&i.annotations, owner);
                for method in &i.methods {
                    self.annotations(&method.annotations, owner);
                }
            }
            Item::Enum(e) => {
                self.annotations(&e.annotations, None);
                for v in &e.variants {
                    self.annotations(&v.annotations, None);
                }
            }
        }
    }

    fn annotations(&mut self, annotations: &[Annotation], owner: Option<&str>) {
        for annotation in annotations {
            for (i, arg) in annotation.args.iter().enumerate() {
                let (key, value) = match arg {
                    AnnoArg::Named(key, value) => (Some(key.as_str()), value),
                    AnnoArg::Pos(value) => (None, value),
                };
                let role = callback_role(&annotation.name, key, i == 0);
                match value {
                    AnnoValue::FunctionRef { path, span } => {
                        self.callback(path, *span, owner, role.unwrap_or(CallbackRole::Custom), false);
                    }
                    AnnoValue::Query { operator, path, span } => {
                        // Exclude the operator even if the declared name is itself "nameof".
                        let mut operand = *span;
                        operand.start += operator.len() as u32;
                        if let Some(role) = role.filter(|_| operator == "nameof") {
                            self.callback(path, operand, owner, role, true);
                        } else {
                            let names: Vec<_> = path.iter().map(String::as_str).collect();
                            self.declaration_path(&names, operand, operator == "typeof");
                        }
                    }
                    // Captions and ordinary metadata strings never bind by spelling.
                    _ => {}
                }
            }
        }
    }

    fn callback(
        &mut self, path: &[String], span: Span, owner: Option<&str>, role: CallbackRole, via_nameof: bool,
    ) {
        let (receiver, member) = match path {
            [member] => (owner, member),
            [class, member] if !self.import_aliases.contains(class) => (Some(class.as_str()), member),
            _ => return,
        };
        let member_id = receiver.and_then(|name| {
            let id = self.scopes[0].get(&format!("{name}.{member}")).copied().flatten()?;
            match self.index.symbols[id].kind {
                "method" => Some(id),
                "field" if role == CallbackRole::Condition && (via_nameof || path.len() == 1) => Some(id),
                _ => None,
            }
        });
        let id = member_id.or_else(|| {
            let free = self.scopes[0].get(member).copied().flatten()?;
            (path.len() == 1 && self.index.symbols[free].kind == "function").then_some(free)
        });
        let Some(id) = id else { return };
        let mut rest = span;
        if let [class, _] = path {
            let Some(&owner_id) = self.module_types.get(class) else { return };
            let Some(at) = self.position(rest, class) else { return };
            self.reference_symbol(owner_id, at);
            rest.start = (at + class.len()) as u32;
        }
        if let Some(at) = self.position(rest, member) {
            self.reference_symbol(id, at);
        }
    }

    /// Like the checker, name queries prefer local values to class names,
    /// and class names to same-spelling module functions or globals.
    pub(super) fn name_query(&mut self, callee: &Expr, args: &[Expr]) -> bool {
        let (ExprKind::Ident(op), [arg]) = (&callee.kind, args) else { return false };
        if !matches!(op.as_str(), "nameof" | "typeof") || self.has_local_binding(op)
            || self.scopes[0].get(op).copied().flatten()
                .is_some_and(|id| self.index.symbols[id].kind == "function")
        {
            return false;
        }
        let mut root = arg;
        let mut path = Vec::new();
        while let ExprKind::Field { base, name } = &root.kind {
            path.push(name.as_str());
            root = base;
        }
        if let ExprKind::Ident(name) = &root.kind {
            if name != "self" && !self.has_local_binding(name) {
                path.push(name);
                path.reverse();
                self.declaration_path(&path, arg.span, false);
                return true;
            }
        }
        // Keep self, shadowed locals, calls and indexing in the regular
        // expression visitor. A query does not execute any of these.
        self.expr(arg);
        true
    }

    fn declaration_path(&mut self, path: &[&str], mut span: Span, type_only: bool) {
        let Some((&head, tail)) = path.split_first() else { return };
        if (!tail.is_empty() && (type_only || self.import_aliases.contains(head)))
            || Type::from_name(head).is_some()
        {
            return;
        }
        let Some(at) = self.position(span, head) else { return };
        let mut ty = if let Some(&id) = self.module_types.get(head) {
            self.reference_symbol(id, at)
        } else if type_only {
            return;
        } else {
            self.reference(head, at)
        };
        span.start = (at + head.len()) as u32;
        for &name in tail {
            let Some(owner) = ty else { break };
            let Some(at) = self.position(span, name) else { break };
            let owner = owner.split_once('<')
                .filter(|(head, _)| self.local_generic_classes.contains(*head))
                .map_or(owner.as_str(), |(head, _)| head);
            ty = self.reference(&format!("{owner}.{name}"), at);
            span.start = (at + name.len()) as u32;
        }
    }
}
