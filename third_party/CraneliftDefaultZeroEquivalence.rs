//! Tiny same-source default-frame-guard equivalence fixture.
//! Run against original pinned Cranelift and later exact vendored patched
//! Cranelift. Only host compiler code generation, no target execution.
//! Compare all target lines exactly (machine bytes and relocation/unwind
//! metadata digest). A separate patched setting assertion is enabled
//! only for the patched dependency build.
use cranelift_codegen::{cursor::{Cursor,FuncCursor},ir::{self,InstBuilder},isa,settings::{self,Configurable}};
use cranelift_module::{default_libcall_names,Linkage,Module,ModuleReloc};
use cranelift_object::{ObjectBuilder,ObjectModule,object::{self,Object}};
use sha2::{Digest,Sha256};

#[test]
fn default_zero_three_desktop_codegen_equivalence(){
    for (target,pic) in [
        ("aarch64-apple-darwin",true),
        ("x86_64-unknown-linux-musl",true),
        ("x86_64-pc-windows-msvc",false)
    ]{
        let mut builder=settings::builder();
        builder.set("use_colocated_libcalls","false").unwrap();
        builder.set("is_pic",if pic{"true"}else{"false"}).unwrap();
        builder.set("unwind_info","true").unwrap();
        let flags=settings::Flags::new(builder);
        #[cfg(wang_patched_frame_guard)]
        assert_eq!(flags.max_final_frame_log2(),0,"default changed");
        let isa=isa::lookup(target.parse().unwrap()).unwrap().finish(flags).unwrap();
        let mut module=ObjectModule::new(ObjectBuilder::new(isa,b"guard-default-equivalence".to_vec(),default_libcall_names()).unwrap());
        let mut sig=module.make_signature();sig.params.push(ir::AbiParam::new(ir::types::I64));sig.returns.push(ir::AbiParam::new(ir::types::I64));
        let external=module.declare_function("fixture_external",Linkage::Import,&sig).unwrap();
        for size in [32,8192]{
            // Deliberately no execution of the generated larger frame;
            // default behavior is compared, not claimed safe at runtime.
            let name=format!("fixture_stack_{size}");
            let f=module.declare_function(&name,Linkage::Export,&sig).unwrap();
            let mut ctx=module.make_context();ctx.func.signature=sig.clone();
            let ext=module.declare_func_in_func(external,&mut ctx.func);
            let slot=ctx.func.create_sized_stack_slot(ir::StackSlotData::new(ir::StackSlotKind::ExplicitSlot,size,4));
            let block=ctx.func.dfg.make_block();let arg=ctx.func.dfg.append_block_param(block,ir::types::I64);
            let mut cursor=FuncCursor::new(&mut ctx.func);cursor.insert_block(block);
            let stack=cursor.ins().stack_addr(ir::types::I64,slot,0);
            let c=cursor.ins().call(ext,&[stack]);let returned=cursor.func.dfg.inst_results(c)[0];
            let result=cursor.ins().iadd(arg,returned);cursor.ins().return_(&[result]);
            ctx.compile(module.isa(),&mut Default::default()).unwrap();
            let code=ctx.compiled_code().unwrap();
            let reloc=format!("{:?}",code.buffer.relocs());
            let unwind=format!("{:?}",code.buffer.unwind_info());
            println!("DEFAULT_ZERO {target} {size} code={:x} relocs={:x} unwind={:x}",Sha256::digest(code.buffer.data()),Sha256::digest(reloc.as_bytes()),Sha256::digest(unwind.as_bytes()));
            let relocs=code.buffer.relocs().iter().map(|r|ModuleReloc::from_mach_reloc(r,&ctx.func,f)).collect::<Vec<_>>();
            module.define_function_bytes(f,u64::from(code.buffer.min_alignment),code.buffer.data(),&relocs).unwrap();
        }
        let bytes=module.finish().emit().unwrap();let obj=object::File::parse(bytes.as_slice()).unwrap();
        println!("DEFAULT_ZERO {target} object={:x} {:?}/{:?}",Sha256::digest(&bytes),obj.format(),obj.architecture());
    }
}
