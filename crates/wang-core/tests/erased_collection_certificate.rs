//! Source exact generic collection identity survives Any without copying the
//! backing storage. A runtime mismatch must stop before guest mutation.
use wang_core::{driver::build_sources,BufferHost,Value,Vm};

fn loaded(source:&str)->Vm<BufferHost>{
    let project=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let mut vm=Vm::new(BufferHost::new());vm.load(project,false).unwrap();vm
}
#[test]
fn ordinary_erasures_keep_aliases_and_exact_scalar_key_element_identity(){
    let mut vm=loaded(r#"
        fn identity(v:any)->any{return v;}
        fn fresh_array()->any{const v:[int32]=[17];return v;}
        fn main(){
            const a:[int32]=[7,8]; const local:any=a; const typed=local as [int32];
            typed[0]=11; Assert(a[0]==11);
            const changed=identity(a) as List<int32>; changed[1]=13; Assert(a[1]==13);
            const returned=fresh_array() as [int32]; Assert(returned[0]==17); returned[0]=29; Assert(returned[0]==29);
            const explicit=a as any; const restored=explicit as [int32]; restored[1]=19; Assert(a[1]==19);
            var selected:any=0; selected=a; const reused=selected as [int32]; reused[0]=23; Assert(a[0]==23);
            const ro:ReadOnlyList<int32> =a; const same=identity(ro) as ReadOnlyList<int32>; Assert(same[0]==23);
            const map:Map<int32,string> =Map.New(); map.Set(1,"before");
            const map_alias=identity(map) as Map<int32,string>; map_alias.Set(1,"after"); Assert(map.GetOr(1,"")=="after");
            const set:Set<int32> =Set.New(); const set_alias=identity(set) as Set<int32>; set_alias.Add(31); Assert(set.Has(31));
            const queue:Queue<int32> =Queue.New(); const queue_alias=identity(queue) as Queue<int32>; queue_alias.Enqueue(37); Assert(queue.Len()==1);
            const scalar=identity(41) as int32; Assert(scalar==41);
            AssertEq(Reflect.TypeOf(local),"array"); AssertEq(Reflect.TypeOf(changed),"list");
        }
    "#);
    assert_eq!(vm.run().unwrap(),0);
}
#[test]
fn wrong_generic_restore_stops_before_body_effect_even_for_empty_cells(){
    for (setup,input,target,still) in [
        ("var a:[int32]=[7];","a","[bool]","a[0]==7"),
        ("var a:List<int32> =List.New();","a","List<int64>","a.Len()==0"),
        ("var a:Map<int32,int32> =Map.New();","a","Map<int64,int32>","a.Len()==0"),
        ("var a:Map<string,int32> =Map.New();","a","Map<string,bool>","a.Len()==0"),
        ("var a:Set<int32> =Set.New();","a","Set<int64>","a.Len()==0"),
        ("var a:Queue<int32> =Queue.New();","a","Queue<bool>","a.Len()==0"),
        ("var a:[int32]=[7]; var view:ReadOnlyList<int32> =a;","view","List<int32>","a[0]==7"),
    ]{
        let source=format!("{setup} var effects:int32=0; fn poison(v:any){{const wrong=v as {target};effects+=1;}} fn try_bad(){{poison({input});}} fn intact()->bool{{return {still} && effects==0;}} fn main(){{}}");
        let mut vm=loaded(&source);
        let errors=vm.run_function(0,"try_bad",vec![]).unwrap_err();
        assert!(errors.iter().any(|e|e.code.as_deref()==Some("E_ANY_COLLECTION_IDENTITY")),"{target}: {errors:?}");
        assert!(matches!(vm.run_function(0,"intact",vec![]).unwrap(),Value::Bool(true)),"{target}");
    }
}
#[test]
fn unproven_raw_host_sequence_cannot_mint_a_generic_identity(){
    let mut vm=loaded("var effects:int32=0;fn recover(v:any){const typed=v as [int32];effects+=1;}fn seen()->int32{return effects;}fn main(){}");
    let errors=vm.run_function(0,"recover",vec![Value::array(vec![Value::Int(7)])]).unwrap_err();
    assert!(errors.iter().any(|e|e.code.as_deref()==Some("E_ANY_COLLECTION_IDENTITY")));
    assert!(matches!(vm.run_function(0,"seen",vec![]).unwrap(),Value::Int(0)));
}
#[test]
fn wbc_collection_origin_exact_roundtrip_and_mismatch_before_effects(){
    use wang_core::hybrid::{build::build_lib2_project,bytecode::Value as BcValue,vm::HybridRegistry};
    let source=r#"
        var effects:int32=0;
        fn identity(v:any)->any{return v;}
        pub fn Probe()->int32{const a:[int32]=[7,8];const b=a;const erased:any=b;const list=identity(erased) as List<int32>;list[0]=11;
            const map:Map<int32,string> = Map.New(); map.Set(1,"a"); const m=identity(map) as Map<int32,string>;m.Set(1,"b");Assert(map.GetOr(1,"")=="b");
            const set:Set<int32> = Set.New(); const s=identity(set) as Set<int32>;s.Add(31);Assert(set.Has(31));
            const queue:Queue<int32> = Queue.New();const q=identity(queue) as Queue<int32>;q.Enqueue(37);Assert(queue.Len()==1);
            const view:ReadOnlyList<int32> = b;const ro=identity(view) as ReadOnlyList<int32>;Assert(ro[0]==11);
            return a[0]+a[1];}
        pub fn Bad()->int32{const a:List<int32> = List.New();const e:any=a;const wrong=e as List<int64>;effects+=1;return wrong.Len();}
        pub fn WrongKey()->int32{const a:Map<int32,int32> = Map.New();const e:any=a;const wrong=e as Map<int64,int32>;effects+=1;return wrong.Len();}
        pub fn WrongReadonly()->int32{const a:[int32]=[7];const view:ReadOnlyList<int32> = a;const e:any=view;const wrong=e as List<int32>;effects+=1;return wrong.Len();}
        pub fn Seen()->int32{return effects;}
        fn main(){}
    "#;
    let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let (_,bytes,report)=build_lib2_project(checked,"typed-any-collection").unwrap();
    assert!(report.aot_only.iter().all(|row|row.key.ends_with("::main")),"{:?}",report.aot_only);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let call=|registry:&mut HybridRegistry,name:&str|{
        let key=registry.export_names().into_iter().find(|n|n.ends_with(&format!(".{name}"))).unwrap();registry.call_export(&key,&[])
    };
    assert_eq!(call(&mut registry,"Probe").unwrap(),BcValue::I32(19));
    for name in ["Bad","WrongKey","WrongReadonly"]{let error=call(&mut registry,name).unwrap_err();assert!(format!("{error:?}").contains("E_ANY_COLLECTION_IDENTITY"),"{name}: {error:?}");}
    assert_eq!(call(&mut registry,"Seen").unwrap(),BcValue::I32(0));
    use sha2::{Digest,Sha256};use wang_core::hybrid::container::Lib2Image;
    let payload=&bytes[..bytes.len()-32];let mut at=12usize;let target=u32::from_le_bytes(payload[at..at+4].try_into().unwrap())as usize;at+=4+target;
    let mut marker=None;
    while at<payload.len(){let len=u32::from_le_bytes(payload[at+1..at+5].try_into().unwrap())as usize;let end=at+37+len;
        if payload[at]==28{marker=Some((at,end));}at=end;}
    let (start,end)=marker.expect("required section28");let mut missing=payload[..start].to_vec();missing.extend_from_slice(&payload[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
    let mut bad=payload.to_vec();bad[end-1]^=1;let digest=Sha256::digest(&bad[start+37..end]);bad[start+5..start+37].copy_from_slice(&digest);let digest=Sha256::digest(&bad);bad.extend_from_slice(&digest);assert!(Lib2Image::decode(&bad).is_err());
}
#[test]
fn wbc_refuses_unimplemented_descriptor_and_preserves_scalar_any(){
    use wang_core::hybrid::build::build_lib2_project;
    let source="pub fn Generic(v:any)->uint32{const items=v as [uint32];return items[0];} pub fn Scalar(v:any)->int32{return v as int32;} fn main(){}";
    let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let (_,_,report)=build_lib2_project(checked,"any-collection-refusal").unwrap();
    assert!(report.aot_only.iter().any(|row|row.key.ends_with("::Generic")),"{:?}",report.aot_only);
    assert!(!report.aot_only.iter().any(|row|row.key.ends_with("::Scalar")),"{:?}",report.aot_only);
}
