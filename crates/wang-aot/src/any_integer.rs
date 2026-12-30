//! Narrow native proof for an erased integer, not a runtime type tag.
use crate::{CheckedProject, Expr, ExprKind, FnState, Inputs, Integer, Res, Type, UnOp, Value};
use wang_core::ast::TypeRefKind;
use wang_core::ir::IntegerPayload;
use wang_core::types::{IntTy, UIntTy};

const UNPROVEN: &str = "E_NATIVE_ANY_INT: cannot cast `any` to an integer without an in-range integer literal; keep a typed integer or use the VM";

impl FnState {
    fn integer_local(
        &self,
        program: &CheckedProject,
        expr: &Expr,
        value: Value,
    ) -> Option<IntegerPayload> {
        let ExprKind::Ident(name) = &expr.kind else { return None };
        if !matches!(program.resolutions.get(expr.id as usize), Some(Res::None)) {
            return None;
        }
        let local = self.lookup(name)?;
        let &(original, n) = self.integer_literals.get(&local.as_u32())?;
        (original == value).then_some(n)
    }

    pub(super) fn integer_binding(
        &self,
        program: &CheckedProject,
        init: &Expr,
        ty: &Type,
        value: Value,
    ) -> Option<IntegerPayload> {
        use IntegerPayload::{Signed, Unsigned};
        // Follow only a direct read or the exact literal lowering. In
        // particular, a folded expression or a no-op cast is not a literal.
        let n = match &init.kind {
            ExprKind::Int(n) if matches!(ty, Type::UInt(_)) => Unsigned(u64::try_from(*n).ok()?),
            ExprKind::Int(n) => Signed(*n),
            ExprKind::WideInt(n) => {
                let Res::Compute { op } = program.resolutions.get(init.id as usize)? else {
                    return None;
                };
                if ty != &Type::UInt(UIntTy::U64)
                    || op.integer != Some(Integer::Unsigned(UIntTy::U64))
                    || !matches!(op.bind(init), Ok(Inputs::Constant(bits)) if bits == *n as i64)
                {
                    return None;
                }
                Unsigned(*n)
            }
            ExprKind::Ident(_) => self.integer_local(program, init, value)?,
            ExprKind::Unary { op: UnOp::Neg, expr } if matches!(ty, Type::Int(_) | Type::LitInt(_)) => {
                let ExprKind::Int(n) = &expr.kind else { return None };
                let Res::Compute { op } = program.resolutions.get(init.id as usize)? else {
                    return None;
                };
                if program.types.get(expr.id as usize) != Some(&Type::Int(IntTy::I64))
                    || !matches!(op.bind(init), Ok(Inputs::Unary(UnOp::Neg, _)))
                    || op.integer.is_some_and(|width| width.ty() != *ty)
                {
                    return None;
                }
                Signed(n.checked_neg()?)
            }
            _ => return None,
        };
        // A typed alias must preserve both family and mathematical value.
        // Erasure forwards evidence; it cannot create or change its tag.
        match ty {
            Type::Any => Some(n),
            Type::LitInt(actual) if Signed(*actual) == n => Some(n),
            _ => n.recover(Integer::of(ty)?).filter(|v| *v == n),
        }
    }

    pub(super) fn recover_integer_literal(
        &self,
        program: &CheckedProject,
        cast: &Expr,
        value: Value,
        target: &Type,
    ) -> Result<Value, String> {
        let ExprKind::Cast { expr, ty } = &cast.kind else { return Err(UNPROVEN.into()) };
        let TypeRefKind::Named { module: None, name, args } = &ty.kind else {
            return Err(UNPROVEN.into());
        };
        let Some(Res::Compute { op }) = program.resolutions.get(cast.id as usize) else {
            return Err(UNPROVEN.into());
        };
        // Check the written width, not a wider storage context. For a
        // lossless integer recovery both native representations have equal bits.
        let width = Integer::of(target).ok_or(UNPROVEN)?;
        if !args.is_empty()
            || Type::from_name(name).as_ref() != Some(target)
            || op.integer != Some(width)
            || self.integer_local(program, expr, value).and_then(|n| n.recover(width)).is_none()
        {
            return Err(UNPROVEN.into());
        }
        Ok(value)
    }
}

// Closed source proof only for the private global storage cohort. A native
// Any word has no runtime tag; never interpret an unproved word as integer.
// The proof neither replaces initializer execution nor constant-folds calls.
mod global_signed {
    use super::*;
    use std::collections::{HashMap, HashSet};
    use wang_core::ast::{Block, Stmt};

    // Proof budget, not a language/project limit: unsupported roots retain
    // the existing hard native Any cast refusal.
    const MAX_DEPTH:usize=64;
    const MAX_STEPS:usize=16384;
    type Locals=HashSet<String>;

    fn scalar(ty:&Type)->bool {
        matches!(ty,Type::Int(IntTy::I64)|Type::LitInt(_))
    }

    fn assigned_globals(project:&CheckedProject)->Option<HashSet<String>> {
        let mut assigned=HashSet::new();
        // Scan *all* checked source statements including unreachable writes,
        // not the executable prefix used by the native emitter.
        let mut pending:Vec<&Block>=project.functions.values().filter_map(|f|f.body.as_ref()).collect();
        while let Some(block)=pending.pop(){
            for stmt in &block.stmts {
                match stmt {
                    Stmt::Assign{target,..}=>match project.resolutions.get(target.id as usize)?{
                        Res::Global{module,name}=>{assigned.insert(format!("m{module}::{name}"));},
                        Res::None if matches!(&target.kind,ExprKind::Ident(_))=>{},
                        _=>return None,
                    },
                    Stmt::If{then_block,else_block,..}=>{
                        pending.push(then_block);if let Some(other)=else_block{pending.push(other);}
                    }
                    Stmt::While{body,..}|Stmt::For{body,..}|Stmt::Block(body)=>pending.push(body),
                    Stmt::Spawn{..}=>return None,
                    _=>{},
                }
            }
        }
        Some(assigned)
    }

    // This initial cohort has no route to unknown host mutation or ordinary
    // pointers. Only exact direct calls, checked scalar computations, exact
    // global/local names, and the reviewed scalar output/assertion builtins
    // may occur anywhere in the checked project.
    fn closed(project:&CheckedProject)->bool {
        project.structs.is_empty()&&project.interfaces.is_empty()
            && !project.types.iter().any(|ty|matches!(ty,Type::Ptr))
            && project.functions.values().all(|f| !f.is_extern&&!f.is_async
                && f.dll.is_none()&&f.mutable_params.is_empty()&&f.take_params.is_empty()
                && f.type_params.is_empty()&&f.generic_instance.is_none()
                && !f.is_specialization_template())
            && project.resolutions.iter().all(|res|match res{
                Res::None|Res::Global{..}|Res::Compute{..}=>true,
                Res::Fn{is_extern,dll,take_params,mutable_params,..}=>!is_extern
                    &&dll.is_none()&&take_params.is_empty()&&mutable_params.is_empty(),
                Res::Builtin{name}=>matches!(name.as_str(),"Assert"|"AssertEq"|"AssertNe"|"Io.Print"|"Io.Println"|"Io.Eprintln"),
                _=>false,
            })
    }

    struct Proof<'a>{
        project:&'a CheckedProject,
        assigned:HashSet<String>,
        globals:HashMap<String,bool>,
        active:HashSet<String>,
        steps:usize,
    }
    impl Proof<'_>{
        fn step(&mut self,depth:usize)->Option<()>{
            if depth>MAX_DEPTH||self.steps>=MAX_STEPS{return None;}
            self.steps+=1;Some(())
        }

        fn global(&mut self,key:&str,depth:usize)->bool{
            if let Some(&valid)=self.globals.get(key){return valid;}
            if self.step(depth).is_none()||!self.active.insert(key.to_owned()){return false;}
            let project=self.project;
            let valid=project.globals.get(key).is_some_and(|g|{
                g.ty==Type::Any&&!g.is_pub&&!g.hot&&g.annotations.is_empty()
                    &&!self.assigned.contains(key)
                    &&g.init.as_ref().is_some_and(|init|self.expr(init,&Locals::new(),depth+1))
            });
            self.active.remove(key);
            self.globals.insert(key.to_owned(),valid);valid
        }

        fn expr(&mut self,expr:&Expr,locals:&Locals,depth:usize)->bool{
            if self.step(depth).is_none(){return false;}
            let project=self.project;
            let Some(ty)=project.types.get(expr.id as usize) else{return false;};
            let Some(res)=project.resolutions.get(expr.id as usize) else{return false;};
            match (&expr.kind,res){
                (ExprKind::Int(_),Res::None)=>*ty==Type::Any||scalar(ty),
                (ExprKind::Ident(name),Res::None)=>*ty==Type::Any&&locals.contains(name),
                (ExprKind::Ident(_)|ExprKind::Field{..},Res::Global{module,name}) if *ty==Type::Any=>
                    self.global(&format!("m{module}::{name}"),depth+1),
                (ExprKind::Call{args,..},Res::Fn{module,name,is_extern:false,dll:None,take_params,mutable_params})
                    if *ty==Type::Any&&take_params.is_empty()&&mutable_params.is_empty()=>{
                    let key=format!("m{module}::{name}");
                    let Some(f)=project.functions.get(&key)else{return false;};
                    if f.key!=key||f.is_pub||f.is_extern||f.is_async||f.dll.is_some()
                        ||!f.type_params.is_empty()||f.generic_instance.is_some()||f.is_specialization_template()
                        ||!f.annotations.is_empty()||!f.take_params.is_empty()||!f.mutable_params.is_empty()
                        ||f.ret!=Type::Any||f.params.len()!=args.len(){return false;}
                    let mut callee=Locals::new();
                    for ((name,expected),arg) in f.params.iter().zip(args){
                        if *expected==Type::Any {
                            if !self.expr(arg,locals,depth+1)||!callee.insert(name.clone()){return false;}
                        }else if *expected!=Type::Int(IntTy::I64)||!self.scalar_tree(arg,depth+1){
                            return false;
                        }
                    }
                    if !self.active.insert(key.clone()){return false;}
                    let valid=f.body.as_ref().is_some_and(|body|self.body(body,&mut callee,depth+1)==Some(true));
                    self.active.remove(&key);valid
                }
                _=>false,
            }
        }

        // Some(true): exact certified return; Some(false): fallthrough;
        // None: proof refused. Local names are scoped, never globally merged.
        fn body(&mut self,body:&Block,locals:&mut Locals,depth:usize)->Option<bool>{
            self.step(depth)?;
            let project=self.project;
            for stmt in &body.stmts{
                self.step(depth)?;
                match stmt{
                    Stmt::Let{name,mutable:false,using_resource:false,ty,init,..}
                        if ty.as_ref().is_none_or(|ty| matches!(&ty.kind,
                            TypeRefKind::Named{module:None,name,args} if name=="any"&&args.is_empty()))
                            &&project.types.get(init.id as usize)==Some(&Type::Any)=>{
                        if !self.expr(init,locals,depth+1){return None;}
                        locals.insert(name.clone());
                    }
                    Stmt::Assign{target,value,..}=>{
                        // Normal scalar side effects are emitted unchanged.
                        if project.types.get(target.id as usize)!=Some(&Type::Int(IntTy::I64))
                            ||!matches!(project.resolutions.get(target.id as usize),Some(Res::Global{..}|Res::None))
                            ||!self.scalar_tree(value,depth+1){return None;}
                    }
                    Stmt::If{cond,then_block,else_block,..}=>{
                        let ExprKind::Bool(flag)=&cond.kind else{return None;};
                        if project.types.get(cond.id as usize)!=Some(&Type::Bool)
                            ||!matches!(project.resolutions.get(cond.id as usize),Some(Res::None)){return None;}
                        let chosen=if *flag{Some(then_block)}else{else_block.as_ref()};
                        if let Some(chosen)=chosen{
                            if self.body(chosen,&mut locals.clone(),depth+1)?{return Some(true);}
                        }
                    }
                    Stmt::Return{value:Some(value),..}=>{
                        return self.expr(value,locals,depth+1).then_some(true);
                    }
                    _=>return None,
                }
            }
            Some(false)
        }
        fn scalar_tree(&mut self,expr:&Expr,depth:usize)->bool{
            if self.step(depth).is_none(){return false;}
            let project=self.project;
            if !project.types.get(expr.id as usize).is_some_and(scalar){return false;}
            let Some(res)=project.resolutions.get(expr.id as usize)else{return false;};
            match (&expr.kind,res){
                (ExprKind::Int(_)|ExprKind::Ident(_),Res::None)=>true,
                (ExprKind::Ident(_)|ExprKind::Field{..},Res::Global{..})=>true,
                (ExprKind::Binary{left,right,..},Res::Compute{..})=>
                    self.scalar_tree(left,depth+1)&&self.scalar_tree(right,depth+1),
                _=>false,
            }
        }
    }

    pub(super) fn certify(project:&CheckedProject)->HashSet<String>{
        if !project.globals.values().any(|g|g.ty==Type::Any)||!closed(project){return HashSet::new();}
        let Some(assigned)=assigned_globals(project)else{return HashSet::new();};
        let mut proof=Proof{project,assigned,globals:HashMap::new(),active:HashSet::new(),steps:0};
        // Deterministic order even when proof budget is exhausted; budget
        // exhaustion certifies no partially analyzed project.
        let mut keys:Vec<_>=project.globals.values().filter(|g|g.ty==Type::Any).map(|g|g.key.as_str()).collect();
        keys.sort_unstable();
        for key in keys{proof.global(key,0);}
        if proof.steps>=MAX_STEPS{return HashSet::new();}
        proof.globals.into_iter().filter_map(|(key,valid)|valid.then_some(key)).collect()
    }

    pub(super) fn recover(project:&CheckedProject,cast:&Expr,target:&Type,certified:&HashSet<String>)->bool{
        let ExprKind::Cast{expr,ty}=&cast.kind else{return false;};
        let TypeRefKind::Named{module:None,name,args}=&ty.kind else{return false;};
        if name!="int64"||!args.is_empty()||*target!=Type::Int(IntTy::I64)
            || project.types.get(expr.id as usize)!=Some(&Type::Any){return false;}
        let Some(Res::Compute{op})=project.resolutions.get(cast.id as usize)else{return false;};
        if op.integer!=Some(Integer::Signed(IntTy::I64)){return false;}
        let Some(Res::Global{module,name})=project.resolutions.get(expr.id as usize)else{return false;};
        certified.contains(&format!("m{module}::{name}"))
    }
}

pub(super) fn certify_signed_globals(project:&CheckedProject)->std::collections::HashSet<String>{
    global_signed::certify(project)
}
pub(super) fn recover_signed_global(project:&CheckedProject,cast:&Expr,target:&Type,certified:&std::collections::HashSet<String>)->bool{
    global_signed::recover(project,cast,target,certified)
}

#[cfg(test)]
mod tests {
    use crate::{tests::in_memory_build, AotCompiler};

    fn lower(source: &str) -> Result<(), String> {
        let build = in_memory_build(source);
        AotCompiler::new(&build, false, Some("x86_64-pc-windows-msvc"), Vec::new(), false)?
            .compile()
            .map(|_| ())
    }

    fn reject(source: &str) {
        let message = lower(source).expect_err("native literal proof must fail");
        assert!(message.contains("E_NATIVE_ANY_INT: cannot cast"), "{source}: {message}");
    }

    #[test]
    fn any_integer_recovery_accepts_aliases_and_exact_target_families() {
        lower(include_str!("../../../tests/fixtures/NativeAnyInteger.wang")).unwrap();
    }

    #[test]
    fn any_integer_recovery_refuses_negative_high_bit_and_narrow_overflow() {
        for (source, n, target, storage) in [
            ("int8", "-1", "uint64", "uint64"),
            ("uint64", "9223372036854775808", "int64", "int64"),
            ("uint64", "18446744073709551615", "int64", "int64"),
            ("uint16", "255", "int8", "int64"),
            ("uint16", "256", "uint8", "uint64"),
            ("int32", "256", "uint8", "uint64"),
        ] {
            reject(&format!(
                "fn main() {{ const n: {source} = {n}; const x: any = n; const y: {storage} = x as {target}; Io.Println(y); }}"
            ));
        }
    }

    #[test]
    fn any_integer_recovery_does_not_infer_unsigned_words() {
        for source in [
            "fn read(v: any) -> uint8 { return v as uint8; } fn main() { Io.Println(read(42)); }",
            "fn main() { const n: uint8 = 7; var v: any = n; v = n; Io.Println(v as uint8); }",
            "fn main() { const n: uint8 = 3; const m: uint8 = n + n; const v: any = m; Io.Println(v as uint8); }",
            "fn main() { const n: uint8 = 3; const v: any = n as uint8; Io.Println(v as uint8); }",
        ] {
            reject(source);
        }
    }

    #[test]
    fn native_any_signed_literals_aliases_and_typed_wrap() {
        lower(include_str!("../../../tests/fixtures/NativeAnySigned.wang")).unwrap();
    }

    #[test]
    fn checked_global_signed_any_uses_closed_initializer_proof_only() {
        lower(include_str!("../../../tests/InitializedAnyGlobals.test.wang")).unwrap();
        lower("const low:any=-9223372036854775808;const high:any=9223372036854775807;fn main(){AssertEq(low as int64,-9223372036854775808);AssertEq(high as int64,9223372036854775807);}").unwrap();
        for source in [
            r#"const slot:any = "not an integer"; fn main(){Io.Println(slot as int64);}"#,
            "const word:uint64=18446744073709551615;const slot:any=word;fn main(){Io.Println(slot as int64);}",
            "var slot:any=7; fn main(){slot=8;Io.Println(slot as int64);}",
            "var slot:any=7; fn unseen(){slot=8;} fn main(){Io.Println(slot as int64);}",
            "const slot:any=7;fn main(){Io.Println(slot as int32);}",
            r#"const slot:any=wrong(7);fn wrong(v:any)->any{return "text";}fn main(){Io.Println(slot as int64);}"#,
            r#"const slot:any=unknown(true,7);fn unknown(flag:bool,v:any)->any{if(flag){return v;}return "text";}fn main(){Io.Println(slot as int64);}"#,
            "const slot:any=9;fn main(){const p=Ptr.Null();Io.Println(slot as int64);}",
        ] {
            let checked=wang_core::driver::build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
            if !source.contains("as int32"){assert!(!super::certify_signed_globals(&checked).contains("m0::slot"),"{source}");}
            if source.contains("not an integer")||source.contains("slot=8")||source.contains("as int32"){reject(source);}
        }
    }

    #[test]
    fn native_any_signed_written_width_precedes_widening() {
        for (n, width) in [("128", 8), ("-129", 8), ("32768", 16), ("2147483648", 32)] {
            reject(&format!(
                "fn main() {{ const n: int64 = {n}; const x: any = n; const y: int64 = x as int{width}; Io.Println(y); }}"
            ));
        }
    }

    #[test]
    fn native_any_signed_unknown_or_reassigned_has_no_origin() {
        for source in [
            "fn read(v: any) -> int { return v as int; } fn main() { Io.Println(read(42)); }",
            "fn get() -> any { const x: any = 42; return x; } fn main() { const v: any = get(); Io.Println(v as int); }",
            "fn main() { var v: any = 42; v = 43; Io.Println(v as int); }",
            "fn read(b: bool) -> int { var v: any = 42; if (b) { v = 43; } return v as int; } fn main() { Io.Println(read(true)); }",
            "fn main() { const n: int = 40 + 2; const x: any = n; Io.Println(x as int); }",
        ] {
            reject(source);
        }
    }
}
