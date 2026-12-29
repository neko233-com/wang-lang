//! Read-only inventory of declarations in compiler-embedded Wang packages.
//! This does not inventory host primitives, synthesized declarations, or external packages.
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use wang_core::{
    ast::{EnumCaseSignature, FnDecl, Item, ModuleAst, Param, ParamMode, TypeRef, TypeRefKind},
    builtin_packages,
    parser::parse_file,
    SourceFile, Span,
};

fn type_key(ty: &TypeRef, generics: &[String]) -> String {
    match &ty.kind {
        TypeRefKind::Named { module, name, args } => {
            if module.is_none() && args.is_empty() {
                if let Some(index) = generics.iter().rposition(|p| p == name) {
                    return format!("$T{index}");
                }
            }
            let base = module
                .as_ref()
                .map_or_else(|| name.clone(), |m| format!("{m}.{name}"));
            if args.is_empty() {
                base
            } else {
                format!(
                    "{base}<{}>",
                    args.iter()
                        .map(|t| type_key(t, generics))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            }
        }
        TypeRefKind::Function { params, ret, scoped, owned } => format!("{}({})->{}", if *owned{"owned closure"}else if *scoped{"closure"}else{"fn"}, params.iter().map(|p| type_key(p,generics)).collect::<Vec<_>>().join(","), type_key(ret,generics)),
        TypeRefKind::Array(inner) => format!("[{}]", type_key(inner, generics)),
        TypeRefKind::FixedArray {
            element, length, ..
        } => format!("[{};{length}]", type_key(element, generics)),
    }
}

fn mode(param: &Param) -> &'static str {
    match param.mode {
        ParamMode::Borrow => "",
        ParamMode::BorrowMut => "var ",
        ParamMode::Take => "take ",
    }
}

fn declaration_name(name: &str, arity: usize) -> String {
    if arity == 0 {
        name.to_owned()
    } else {
        format!("{name}<{arity}>")
    }
}

fn generic_display(names: &[String]) -> String {
    if names.is_empty() {
        String::new()
    } else {
        format!("<{}>", names.join(", "))
    }
}

fn fn_generics(f: &FnDecl) -> String {
    if f.type_params.is_empty() {
        return String::new();
    }
    let params = f
        .type_params
        .iter()
        .enumerate()
        .map(|(i, name)| {
            f.type_bounds
                .iter()
                .find(|(index, _)| *index == i)
                .map_or_else(
                    || name.clone(),
                    |(_, bound)| format!("{name}: {}", bound.display()),
                )
        })
        .collect::<Vec<_>>();
    format!("<{}>", params.join(", "))
}

struct Inventory<'a> {
    package: &'a str,
    source: &'a SourceFile,
    rows: &'a mut BTreeMap<String, Value>,
}

impl Inventory<'_> {
    fn add(
        &mut self,
        key: &str,
        display: &str,
        kind: &str,
        signature: String,
        span: Span,
    ) -> Result<(), String> {
        let id = format!("{}::{key}", self.package);
        if span.start > span.end || span.end as usize > self.source.text.len() {
            return Err(format!("invalid declaration span: {id}"));
        }
        let row = json!({
            "id": id, "name": format!("{}.{display}", self.package), "kind": kind,
            "signature": signature, "source": self.source.display_path(),
            "span": { "start": span.start, "end": span.end }
        });
        if self.rows.insert(id.clone(), row).is_some() {
            return Err(format!("duplicate API identity: {id}"));
        }
        Ok(())
    }

    fn function(
        &mut self,
        f: &FnDecl,
        owner: Option<(&str, &str, &[String])>,
        kind: &str,
        interface_method: bool,
    ) -> Result<(), String> {
        if !f.is_pub && !interface_method {
            return Ok(());
        }
        let mut generics = owner.map_or_else(Vec::new, |(_, _, p)| p.to_vec());
        // A method's own generic parameter shadows an enclosing parameter.
        generics.extend(f.type_params.iter().cloned());
        let key_types = f
            .params
            .iter()
            .map(|p| format!("{}{}", mode(p), type_key(&p.ty, &generics)))
            .collect::<Vec<_>>()
            .join(",");
        let name = declaration_name(&f.name, f.type_params.len());
        let (prefix, display_prefix) = owner.map_or_else(
            || (String::new(), String::new()),
            |(key, display, _)| (format!("{key}."), format!("{display}.")),
        );
        let params = f
            .params
            .iter()
            .map(|p| format!("{}{}: {}", mode(p), p.name, p.ty.display()))
            .collect::<Vec<_>>()
            .join(", ");
        let ret = f
            .ret
            .as_ref()
            .map_or_else(String::new, |ty| format!(" -> {}", ty.display()));
        let qualifier = if kind == "associated-function" {
            "static "
        } else {
            ""
        };
        let async_kw = if f.is_async { "async " } else { "" };
        let external = if f.is_extern() && !interface_method {
            "extern "
        } else {
            ""
        };
        let signature = format!(
            "pub {qualifier}{async_kw}{external}fn {}{}({params}){ret}",
            f.name,
            fn_generics(f)
        );
        self.add(
            &format!("{prefix}{name}({key_types})"),
            &format!("{display_prefix}{}", f.name),
            kind,
            signature,
            f.span,
        )
    }

    fn collect(&mut self, ast: &ModuleAst) -> Result<(), String> {
        for item in &ast.items {
            match item {
                Item::Fn(f) => self.function(f, None, "function", false)?,
                Item::Struct(d) if d.is_pub => {
                    let key = declaration_name(&d.name, d.type_params.len());
                    let kind = if d.is_value { "struct" } else { "class" };
                    let implements = if d.implements.is_empty() {
                        String::new()
                    } else {
                        format!(" implements {}", d.implements.join(", "))
                    };
                    self.add(
                        &key,
                        &d.name,
                        kind,
                        format!(
                            "pub {kind} {}{}{}",
                            d.name,
                            generic_display(&d.type_params),
                            implements
                        ),
                        d.span,
                    )?;
                    for field in &d.fields {
                        let readonly = if field.readonly { "readonly " } else { "" };
                        // Wang class fields are public when the class is public.
                        self.add(
                            &format!("{key}.{}", field.name),
                            &format!("{}.{}", d.name, field.name),
                            "field",
                            format!("{readonly}{}: {}", field.name, field.ty.display()),
                            field.span.join(field.ty.span),
                        )?;
                    }
                    let owner = Some((key.as_str(), d.name.as_str(), d.type_params.as_slice()));
                    for m in &d.methods {
                        self.function(m, owner, "method", false)?;
                    }
                    for m in &d.associated {
                        self.function(m, owner, "associated-function", false)?;
                    }
                }
                Item::Interface(d) if d.is_pub => {
                    self.add(
                        &d.name,
                        &d.name,
                        "interface",
                        format!("pub interface {}", d.name),
                        d.span,
                    )?;
                    for m in &d.methods {
                        self.function(
                            m,
                            Some((d.name.as_str(), d.name.as_str(), &[])),
                            "interface-method",
                            true,
                        )?;
                    }
                }
                Item::Enum(d) if d.is_pub => {
                    self.add(
                        &d.name,
                        &d.name,
                        "enum",
                        format!("pub enum {}", d.name),
                        d.span,
                    )?;
                    for v in &d.variants {
                        let signature = match &v.case_signature {
                            None => format!("{} = {}", v.name, v.value),
                            Some(EnumCaseSignature::Unit) => format!("{}()", v.name),
                            Some(EnumCaseSignature::Value(t)) => {
                                format!("{}({})", v.name, t.display())
                            }
                        };
                        self.add(
                            &format!("{}.{}", d.name, v.name),
                            &format!("{}.{}", d.name, v.name),
                            "enum-variant",
                            signature,
                            v.span,
                        )?;
                    }
                }
                Item::Global(d) if d.is_pub => {
                    let binding = if d.mutable { "var" } else { "const" };
                    let hot = if d.hot { "hot " } else { "" };
                    // Inferred global types are deliberately not presented as checked types.
                    let ty = d.ty.as_ref().map_or_else(
                        || " /* inferred */".to_owned(),
                        |ty| format!(": {}", ty.display()),
                    );
                    self.add(
                        &d.name,
                        &d.name,
                        "global",
                        format!("public static {hot}{binding} {}{ty}", d.name),
                        d.span,
                    )?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

pub fn inventory(package: Option<&str>) -> Result<Value, String> {
    // Legacy selectors are explicit aliases of one canonical package. Never
    // emit duplicate inventory identities or accept arbitrary case folding.
    let package = match package {
        Some(name) => Some(builtin_packages::lookup(name).ok_or("unknown builtin package")?.name),
        None => None,
    };
    let mut rows = BTreeMap::new();
    let mut packages = Vec::new();
    let mut names = HashSet::new();
    for entry in builtin_packages::all() {
        if !names.insert(entry.name) {
            return Err(format!("duplicate builtin package: {}", entry.name));
        }
        if package.is_some_and(|name| name != entry.name) {
            continue;
        }
        let path = format!("crates/wang-core/stdlib/{}", entry.physical_file);
        let source = SourceFile::new(path, entry.source);
        let (ast, diagnostics) = parse_file(source.clone());
        if !diagnostics.is_empty() {
            return Err(wang_core::render_diagnostics(&diagnostics));
        }
        Inventory {
            package: entry.name,
            source: &source,
            rows: &mut rows,
        }
        .collect(&ast)?;
        packages.push(entry.name);
    }
    if packages.is_empty() {
        return Err("unknown builtin package".to_string());
    }
    packages.sort_unstable();
    Ok(json!({
        "format": "wang-api-inventory/1",
        "version": env!("CARGO_PKG_VERSION"),
        "coverage": "stdlib",
        "scope": "source-declared-public-standard-library",
        "packages": packages,
        "entries": rows.into_values().collect::<Vec<_>>()
    }))
}

pub fn run(package: Option<&str>, compact: bool) {
    match inventory(package) {
        Ok(value) => {
            if compact {
                println!("{value}");
            } else {
                println!("{value:#}");
            }
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_inventory_is_deterministic_and_source_backed() {
        let first = inventory(Some("Checksum")).unwrap();
        assert_eq!(first, inventory(Some("checksum")).unwrap());
        assert!(inventory(Some("CHECKSUM")).is_err());
        assert_eq!(first["packages"], json!(["Checksum"]));
        assert_eq!(first["coverage"], "stdlib");
        let entries = first["entries"].as_array().unwrap();
        let public = entries
            .iter()
            .find(|x| x["id"] == "Checksum::crc32(bytes)")
            .unwrap();
        assert_eq!(public["signature"], "pub fn crc32(data: bytes) -> int64");
        let field = entries
            .iter()
            .find(|x| x["id"] == "Checksum::Adler32.a")
            .unwrap();
        assert_eq!(field["kind"], "field");
        assert!(entries
            .iter()
            .all(|x| x["source"] == "crates/wang-core/stdlib/Checksum.wang"));
        assert!(entries
            .iter()
            .all(|x| x["id"] != "Checksum::nibble_table()"));
        let source = builtin_packages::lookup("checksum").unwrap().source;
        let start = public["span"]["start"].as_u64().unwrap() as usize;
        let end = public["span"]["end"].as_u64().unwrap() as usize;
        assert!(source[start..end].contains("fn crc32("));
    }

    #[test]
    fn nominal_generic_and_global_declarations_use_stable_identities() {
        let source = SourceFile::new(
            "Fixture.wang",
            r#"
            public static const GlobalName: string = "fixture";
            pub class Container<T> {
                readonly value: T;
                pub fn Get() -> T { return self.value; }
                fn hidden() {}
            }
            pub fn passthrough<U>(var value: U) -> U { return value; }
            fn private_helper() {}
        "#,
        );
        let (ast, diagnostics) = parse_file(source.clone());
        assert!(
            diagnostics.is_empty(),
            "{}",
            wang_core::render_diagnostics(&diagnostics)
        );
        let mut rows = BTreeMap::new();
        Inventory {
            package: "fixture",
            source: &source,
            rows: &mut rows,
        }
        .collect(&ast)
        .unwrap();
        assert_eq!(
            rows["fixture::GlobalName"]["signature"],
            "public static const GlobalName: string"
        );
        assert_eq!(
            rows["fixture::Container<1>.value"]["signature"],
            "readonly value: T"
        );
        assert!(rows.contains_key("fixture::Container<1>.Get()"));
        assert!(rows.contains_key("fixture::passthrough<1>(var $T0)"));
        assert!(!rows.contains_key("fixture::Container<1>.hidden()"));
        assert!(!rows.contains_key("fixture::private_helper()"));
    }

    #[test]
    fn all_registered_package_sources_are_inventoried() {
        let value = inventory(None).unwrap();
        let entries = value["entries"].as_array().unwrap();
        assert_eq!(
            value["packages"].as_array().unwrap().len(),
            builtin_packages::all().len()
        );
        assert!(entries.len() > 100);
        assert!(entries
            .windows(2)
            .all(|pair| pair[0]["id"].as_str() < pair[1]["id"].as_str()));
        assert!(inventory(Some("not-a-package")).is_err());
    }
}
