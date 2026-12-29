use crate::source::Span;

pub type ExprId = u32;

#[derive(Debug, Clone, Default)]
pub struct ModuleAst {
    pub items: Vec<Item>,
}

#[derive(Debug, Clone)]
pub enum Item {
    Fn(FnDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
    Interface(InterfaceDecl),
    Global(GlobalDecl),
    Import(ImportDecl),
}

/// An integral enumeration or a private parenthesized value enumeration.
/// Integral cases still require explicit, distinct integer values.
#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub name: String,
    pub is_pub: bool,
    pub annotations: Vec<Annotation>,
    pub variants: Vec<EnumVariant>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumVariant {
    pub name: String,
    /// Variant-level annotations (for example `@WangSymbol`).
    pub annotations: Vec<Annotation>,
    /// Integral enums have no parenthesized case signature.
    pub value: i64,
    pub case_signature: Option<EnumCaseSignature>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum EnumCaseSignature {
    Unit,
    Value(TypeRef),
}

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub name: String,
    pub is_pub: bool,
    pub is_async: bool,
    pub type_params: Vec<String>,
    /// Optional source-written bounds keyed by parameter declaration ordinal.
    pub type_bounds: Vec<(usize, TypeRef)>,
    pub annotations: Vec<Annotation>,
    pub params: Vec<Param>,
    pub ret: Option<TypeRef>,
    pub body: Option<Block>,
    /// DLL name bound by an `extern "kernel32.dll" { ... }` block; `None` for
    /// a bare `extern fn` and for ordinary functions.
    pub dll: Option<String>,
    pub span: Span,
}

impl FnDecl {
    pub fn is_extern(&self) -> bool {
        self.body.is_none()
    }
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: TypeRef,
    pub span: Span,
    pub mode: ParamMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamMode {
    Borrow,
    BorrowMut,
    Take,
}

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub name: String,
    /// `struct` stores a copyable record; `class` stores an object reference.
    pub is_value: bool,
    pub is_pub: bool,
    /// Explicit contextual private struct modifier; ordinary identifiers unchanged.
    pub is_private: bool,
    pub annotations: Vec<Annotation>,
    pub type_params: Vec<String>,
    pub implements: Vec<String>,
    /// Name-token spans in the same order as implements; qualifiers are not
    /// part of the selected name token.
    pub implements_spans: Vec<Span>,
    pub fields: Vec<FieldDecl>,
    pub methods: Vec<FnDecl>,
    pub associated: Vec<FnDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct InterfaceDecl {
    pub name: String,
    pub is_pub: bool,
    pub annotations: Vec<Annotation>,
    pub methods: Vec<FnDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub name: String,
    pub readonly: bool,
    /// Explicit module-private class field; spelling alone never changes visibility.
    pub is_private: bool,
    pub annotations: Vec<Annotation>,
    pub ty: TypeRef,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct GlobalDecl {
    pub name: String,
    pub is_pub: bool,
    pub mutable: bool,
    pub hot: bool,
    pub annotations: Vec<Annotation>,
    pub ty: Option<TypeRef>,
    pub init: Option<Expr>,
    pub span: Span,
}

/// Explicit extension marker on an ordinary module-level function.
pub(crate) const EXTENSION_ANNOTATION: &str = "Extension";
/// Existing hot-migration default for a newly added reference-class field.
pub(crate) const HOT_FIELD_DEFAULT_ANNOTATION: &str = "Default";

/// Source spellings shared by the checker, VM and native test discovery.
#[doc(hidden)]
pub mod test_annotation {
    pub const TEST: &str = "Test";
    pub const SKIP: &str = "Skip";
    pub const IGNORE: &str = "Ignore";
    pub const PLATFORM: &str = "Platform";

    pub(crate) fn replacement_for_retired(name: &str) -> Option<&'static str> {
        match name {
            "test" => Some(TEST),
            "skip" => Some(SKIP),
            "ignore" => Some(IGNORE),
            "platform" => Some(PLATFORM),
            _ => None,
        }
    }
}

/// A compile-time annotation such as `@Component` or
/// `@System(phase = "update", order = 10)`. Annotations are retained in the
/// binary and exposed through the `reflect` builtin namespace.
#[derive(Debug, Clone)]
pub struct Annotation {
    pub name: String,
    pub args: Vec<AnnoArg>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum AnnoArg {
    Pos(AnnoValue),
    Named(String, AnnoValue),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CallbackRole { Condition, Action, Custom }

/// Only these editor callback slots reinterpret a bare identifier.
/// @Editor.Button(Reset) is a caption. @Button belongs to the caller.
pub(crate) fn callback_role(name: &str, key: Option<&str>, first: bool) -> Option<CallbackRole> {
    match (name, key) {
        ("Editor.ShowIf" | "Editor.EnableIf", None) if first => Some(CallbackRole::Condition),
        ("Editor.OnValueChanged", None) if first => Some(CallbackRole::Action),
        ("Editor.Button", Some("onClick")) => Some(CallbackRole::Action),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub enum AnnoValue {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    /// Parser-only declaration reference. Checked modules carry ordinary strings.
    Query { operator: String, path: Vec<String>, span: Span },
    FunctionRef { path: Vec<String>, span: Span },
}

impl AnnoValue {
    pub fn as_string(&self) -> String {
        match self {
            AnnoValue::Int(v) => v.to_string(),
            AnnoValue::Float(v) => v.to_string(),
            AnnoValue::Str(s) => s.clone(),
            AnnoValue::Bool(b) => b.to_string(),
            AnnoValue::Query { operator, path, .. } => format!("{operator}({})", path.join(".")),
            AnnoValue::FunctionRef { path, .. } => path.join("."),
        }
    }
}

impl Annotation {
    /// Look up a named argument, falling back to positional arguments by
    /// index (for example `"0"`). The Java-style `"value"` key maps to the
    /// first positional argument when no named `value` exists.
    pub fn get_arg(&self, key: &str) -> Option<String> {
        if key == "value" {
            for arg in &self.args {
                if let AnnoArg::Named(name, value) = arg {
                    if name == key {
                        return Some(value.as_string());
                    }
                }
            }
            return self.args.iter().find_map(|a| match a {
                AnnoArg::Pos(v) => Some(v.as_string()),
                AnnoArg::Named(_, _) => None,
            });
        }
        if let Some(index) = parse_reflect_index(key) {
            let positional: Vec<&AnnoValue> = self
                .args
                .iter()
                .filter_map(|a| match a {
                    AnnoArg::Pos(v) => Some(v),
                    AnnoArg::Named(_, _) => None,
                })
                .collect();
            return positional.get(index).map(|v| v.as_string());
        }
        for arg in &self.args {
            if let AnnoArg::Named(name, value) = arg {
                if name == key {
                    return Some(value.as_string());
                }
            }
        }
        None
    }

    pub fn positional(&self) -> Vec<String> {
        self.args
            .iter()
            .filter_map(|a| match a {
                AnnoArg::Pos(v) => Some(v.as_string()),
                AnnoArg::Named(_, _) => None,
            })
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct ImportDecl {
    pub path: ImportPath,
    pub alias: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ImportPath {
    File(String),
    Package(String),
}

#[derive(Debug, Clone)]
pub struct TypeRef {
    pub kind: TypeRefKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum TypeRefKind {
    Named {
        module: Option<String>,
        name: String,
        args: Vec<TypeRef>,
    },
    Function { params: Vec<TypeRef>, ret: Box<TypeRef>, scoped:bool, owned:bool },
    Array(Box<TypeRef>),
    FixedArray {
        element: Box<TypeRef>,
        length: i64,
        length_span: Span,
    },
}

impl TypeRef {
    pub fn named(name: impl Into<String>, span: Span) -> Self {
        Self {
            kind: TypeRefKind::Named {
                module: None,
                name: name.into(),
                args: Vec::new(),
            },
            span,
        }
    }

    pub fn contains_function_type(&self) -> bool {
        match &self.kind {
            TypeRefKind::Function { .. } => true,
            TypeRefKind::Named { args, .. } => args.iter().any(Self::contains_function_type),
            TypeRefKind::Array(t) | TypeRefKind::FixedArray { element: t, .. } => t.contains_function_type(),
        }
    }

    pub fn display(&self) -> String {
        match &self.kind {
            TypeRefKind::Named { module, name, args } => {
                let base = match module {
                    Some(m) => format!("{}.{}", m, name),
                    None => name.clone(),
                };
                if args.is_empty() {
                    base
                } else {
                    format!(
                        "{}<{}>",
                        base,
                        args.iter()
                            .map(|a| a.display())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
            TypeRefKind::Function { params, ret, scoped, owned } => format!("{}({}) -> {}", if *owned{"owned closure"}else if *scoped{"closure"}else{"fn"}, params.iter().map(TypeRef::display).collect::<Vec<_>>().join(", "), ret.display()),
            TypeRefKind::Array(inner) => format!("[{}]", inner.display()),
            TypeRefKind::FixedArray { element, length, .. } => {
                format!("[{}; {length}]", element.display())
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

pub(crate) fn parse_reflect_index(text: &str) -> Option<usize> {
    let digits = text.strip_prefix('+').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse::<usize>().ok()
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Let {
        name: String,
        mutable: bool,
        /// Contextual lexical owner modifier, valid only for checked acquire.
        using_resource: bool,
        ty: Option<TypeRef>,
        init: Expr,
        span: Span,
    },
    Assign {
        target: Expr,
        op: AssignOp,
        value: Expr,
        span: Span,
    },
    Expr(Expr),
    If {
        cond: Expr,
        then_block: Block,
        else_block: Option<Block>,
        span: Span,
    },
    While {
        cond: Expr,
        body: Block,
        span: Span,
    },
    For {
        var: String,
        start: Expr,
        end: Expr,
        body: Block,
        span: Span,
    },
    Break(Span),
    Continue(Span),
    Return {
        value: Option<Expr>,
        span: Span,
    },
    Spawn {
        call: Expr,
        span: Span,
    },
    Block(Block),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub id: ExprId,
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub pattern: MatchPattern,
    pub guard: Option<Expr>,
    pub result: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum MatchPattern {
    Any,
    InlineSum { variant: crate::types::InlineVariant, binding: Option<(String, Span)> },
    Constant(Expr),
    /// `rest` is the boundary between prefix and suffix, not an item.
    Sequence { items: Vec<MatchPattern>, rest: Option<usize> },
}

impl MatchPattern {
    pub fn visit(&self, f: &mut impl FnMut(&Expr)) {
        match self {
            Self::Any | Self::InlineSum { .. } => {}
            Self::Constant(e) => f(e),
            Self::Sequence { items, .. } => {
                for item in items { item.visit(f); }
            }
        }
    }

    fn visit_mut(&mut self, visit: &mut impl FnMut(&mut Expr)) {
        match self {
            Self::Any | Self::InlineSum { .. } => {}
            Self::Constant(e) => visit_expr_mut(e, visit),
            Self::Sequence { items, .. } => {
                for item in items { item.visit_mut(visit); }
            }
        }
    }
}

/// Both values come independently from the same decimal token. Preserve
/// the narrow rounding before a checked float32 value enters an f64 carrier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloatLiteral {
    binary64: f64,
    binary32: f32,
}

impl FloatLiteral {
    pub const fn new(binary64: f64, binary32: f32) -> Self {
        Self { binary64, binary32 }
    }

    pub const fn binary64(self) -> f64 {
        self.binary64
    }

    pub fn widened_binary32(self) -> f64 {
        f64::from(self.binary32)
    }
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Int(i64),
    /// A positive source magnitude that needs a checked uint64 context.
    WideInt(u64),
    Float(FloatLiteral),
    Bool(bool),
    Str(Vec<StrSeg>),
    /// `b"..."` byte literal: owned buffer of raw bytes.
    BytesLit(Vec<u8>),
    Ident(String),
    Unary {
        op: UnOp,
        expr: Box<Expr>,
    },
    Await(Box<Expr>),
    /// Expression lambda used in checked callbacks; an empty `param` is the
    /// zero-argument form `() => expr`.
    Lambda {
        param: String,
        body: Box<Expr>,
    },
    Match {
        subject: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    /// Explicit type arguments attached to a generic function/method callee.
    TypeApply {
        callee: Box<Expr>,
        type_args: Vec<TypeRef>,
    },
    Field {
        base: Box<Expr>,
        name: String,
    },
    /// `EnumName.Variant`: a resolved closed-set constant carrying its integer
    /// tag and the owning enum's fully qualified key.
    EnumVariant {
        enum_key: String,
        variant: String,
        value: i64,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    Array(Vec<Expr>),
    StructLit {
        module: Option<String>,
        name: String,
        /// Constructor-only source type arguments, consumed by the checker.
        type_args: Vec<TypeRef>,
        fields: Vec<(String, Expr)>,
    },
    Cast {
        expr: Box<Expr>,
        ty: TypeRef,
    },
}

#[derive(Debug, Clone)]
pub enum StrSeg {
    Text(String),
    Expr(Expr),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

impl ModuleAst {
    /// Assign globally unique expression ids. Modules are parsed separately,
    /// so ids start at zero in every file and are rebased here.
    pub fn renumber(&mut self, next: &mut ExprId) {
        self.renumber_with_functions(next, &mut |_, _| {});
    }

    pub(crate) fn renumber_with_functions(
        &mut self, next: &mut ExprId,
        free_function: &mut impl FnMut(&FnDecl, std::ops::Range<ExprId>),
    ) {
        self.renumber_observed(next, free_function, &mut |_| {});
    }

    /// Observe exactly the source expressions that receive the checker's
    /// global IDs, without introducing a parallel tree traversal.
    pub(crate) fn renumber_observed(
        &mut self, next: &mut ExprId,
        free_function: &mut impl FnMut(&FnDecl, std::ops::Range<ExprId>),
        observe: &mut impl FnMut(&Expr),
    ) {
        for item in &mut self.items {
            match item {
                Item::Fn(f) => {
                    if let Some(body) = &mut f.body {
                        let first = *next;
                        renumber_block_observed(body, next, observe);
                        free_function(f, first..*next);
                    }
                }
                Item::Struct(s) => {
                    for method in s.methods.iter_mut().chain(&mut s.associated) {
                        if let Some(body) = &mut method.body {
                            renumber_block_observed(body, next, observe);
                        }
                    }
                }
                Item::Import(_) => {}
                Item::Interface(_) => {}
                Item::Enum(_) => {}
                Item::Global(g) => {
                    if let Some(init) = &mut g.init {
                        renumber_expr(init, next, observe);
                    }
                }
            }
        }
    }
}

pub(crate) fn renumber_block(block: &mut Block, next: &mut ExprId) {
    renumber_block_observed(block, next, &mut |_| {});
}

fn renumber_block_observed(block: &mut Block, next: &mut ExprId, observe: &mut impl FnMut(&Expr)) {
    visit_block_mut(block, &mut |expr| {
        expr.id = *next;
        *next += 1;
        observe(expr);
    });
}

fn renumber_expr(expr: &mut Expr, next: &mut ExprId, observe: &mut impl FnMut(&Expr)) {
    visit_expr_mut(expr, &mut |expr| {
        expr.id = *next;
        *next += 1;
        observe(expr);
    });
}

// Stable pre-order traversal for ID assignment and checked constant folding.
// A replacement participates in traversal in place of its original children.
pub(crate) fn visit_block_mut(block: &mut Block, visit: &mut impl FnMut(&mut Expr)) {
    for stmt in &mut block.stmts {
        match stmt {
            Stmt::Let { init, .. } => visit_expr_mut(init, visit),
            Stmt::Assign { target, value, .. } => {
                visit_expr_mut(target, visit);
                visit_expr_mut(value, visit);
            }
            Stmt::Expr(e) => visit_expr_mut(e, visit),
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                visit_expr_mut(cond, visit);
                visit_block_mut(then_block, visit);
                if let Some(b) = else_block {
                    visit_block_mut(b, visit);
                }
            }
            Stmt::While { cond, body, .. } => {
                visit_expr_mut(cond, visit);
                visit_block_mut(body, visit);
            }
            Stmt::For {
                start, end, body, ..
            } => {
                visit_expr_mut(start, visit);
                visit_expr_mut(end, visit);
                visit_block_mut(body, visit);
            }
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Return { value: None, .. } => {}
            Stmt::Return { value: Some(e), .. } => visit_expr_mut(e, visit),
            Stmt::Spawn { call, .. } => visit_expr_mut(call, visit),
            Stmt::Block(b) => visit_block_mut(b, visit),
        }
    }
}

pub(crate) fn visit_expr_mut(expr: &mut Expr, visit: &mut impl FnMut(&mut Expr)) {
    visit(expr);
    match &mut expr.kind {
        ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Ident(_)
        | ExprKind::BytesLit(_) => {}
        ExprKind::Str(segs) => {
            for seg in segs {
                if let StrSeg::Expr(e) = seg {
                    visit_expr_mut(e, visit);
                }
            }
        }
        ExprKind::Unary { expr, .. } => visit_expr_mut(expr, visit),
        ExprKind::Await(expr) => visit_expr_mut(expr, visit),
        ExprKind::Lambda { body, .. } => visit_expr_mut(body, visit),
        ExprKind::Match { subject, arms } => {
            visit_expr_mut(subject, visit);
            for arm in arms {
                arm.pattern.visit_mut(visit);
                if let Some(guard) = &mut arm.guard { visit_expr_mut(guard, visit); }
                visit_expr_mut(&mut arm.result, visit);
            }
        }
        ExprKind::Binary { left, right, .. } => {
            visit_expr_mut(left, visit);
            visit_expr_mut(right, visit);
        }
        ExprKind::Range { start, end } => {
            visit_expr_mut(start, visit);
            visit_expr_mut(end, visit);
        }
        ExprKind::Call { callee, args } => {
            visit_expr_mut(callee, visit);
            for arg in args {
                visit_expr_mut(arg, visit);
            }
        }
        ExprKind::TypeApply { callee, .. } => visit_expr_mut(callee, visit),
        ExprKind::Field { base, .. } => visit_expr_mut(base, visit),
        ExprKind::EnumVariant { .. } => {}
        ExprKind::Index { base, index } => {
            visit_expr_mut(base, visit);
            visit_expr_mut(index, visit);
        }
        ExprKind::Array(items) => {
            for item in items {
                visit_expr_mut(item, visit);
            }
        }
        ExprKind::StructLit { fields, .. } => {
            for (_, e) in fields {
                visit_expr_mut(e, visit);
            }
        }
        ExprKind::Cast { expr, .. } => visit_expr_mut(expr, visit),
    }
}
