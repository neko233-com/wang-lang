// Optional exact import qualifier capture for the reviewed local refactor lane.
// The normal compiler never lexes or allocates this structure.
use super::*;
use crate::lexer::{self,TokenKind,StrPart};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone,Copy)]
pub(super) enum Location { Exact(Span), Constructor(Span), BeforeName(Span) }
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub(crate) struct Binding { pub role:&'static str,pub key:String,pub target:usize }
pub(crate) type Sites=BTreeMap<(u32,u32),BTreeSet<Binding>>;
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct ByteReflectionSite { pub module:usize,pub callee:Span,pub argument:Span,pub raw:String }
pub(crate) type ByteReflectionSites=BTreeMap<ExprId,ByteReflectionSite>;
#[derive(Clone,Debug)]
struct ExpectedEditorFactory{ id:ExprId,target:usize,member:String }
pub(crate) struct Evidence { pub valid:bool,pub sites:Sites,pub byte_reflections:ByteReflectionSites,pub editor_factory:Option<(ExprId,Binding)> }
#[derive(PartialEq,Eq)]
enum MarkKind { Ident(String), Dot, New, Other }
struct Mark { span:Span,kind:MarkKind }
pub(super) struct Capture {
    module:usize,alias:String,target:usize,marks:Vec<Mark>,sites:Sites,valid:bool,byte_reflections:ByteReflectionSites,editor_factory_expected:Option<ExpectedEditorFactory>,editor_factory_verified:Option<(ExprId,Binding)>,
}
impl Capture {
    pub(super) fn new(module:usize,alias:&str,target:usize,unit:&ModuleUnit)->Self{
        let source=unit.source.clone();
        let mut annotations=Vec::new();
        let mut add=|values:&[Annotation]|annotations.extend(values.iter().map(|a|a.span));
        for item in &unit.ast.items{
            match item{
                Item::Import(_)=>{},
                Item::Fn(f)=>add(&f.annotations),
                Item::Global(g)=>add(&g.annotations),
                Item::Struct(s)=>{
                    add(&s.annotations);
                    for field in &s.fields{add(&field.annotations);}
                    for method in s.methods.iter().chain(&s.associated){add(&method.annotations);}
                },
                Item::Interface(i)=>{
                    add(&i.annotations);
                    for method in &i.methods{add(&method.annotations);}
                },
                Item::Enum(e)=>{
                    add(&e.annotations);
                    for variant in &e.variants{add(&variant.annotations);}
                },
            }
        }
        let mut marks=Vec::new();let mut valid=true;
        let mut ranges=vec![(source.code_start(),source.text.len())];
        while let Some((start,end))=ranges.pop(){
            let (tokens,diag)=lexer::lex_range(source.clone(),start,end);
            if crate::source::has_errors(&diag){valid=false;break;}
            for token in tokens{
                let kind=match token.kind{
                    TokenKind::Ident(name)=>MarkKind::Ident(name),
                    TokenKind::Dot=>MarkKind::Dot,
                    TokenKind::New=>MarkKind::New,
                    TokenKind::Str(parts)=>{
                        ranges.extend(parts.into_iter().filter_map(|part|{
                            let StrPart::Expr(_,span)=part else{return None;};
                            Some((span.start as usize,span.end as usize))
                        }));MarkKind::Other
                    }
                    TokenKind::Eof=>continue,
                    _=>MarkKind::Other,
                };
                marks.push(Mark{span:token.span,kind});
                if marks.len()>262144 {valid=false;break;}
            }
            if !valid{break;}
        }
        marks.sort_by_key(|mark|mark.span.start);
        annotations.sort_by_key(|span|span.start);
        let mut greatest_end=0;
        for span in &mut annotations{greatest_end=greatest_end.max(span.end);span.end=greatest_end;}
        if marks.iter().any(|mark|{
            if !matches!(&mark.kind,MarkKind::Ident(name)if name==alias){return false;}
            let at=annotations.partition_point(|s|s.start<=mark.span.start);
            at>0&&annotations[at-1].end>=mark.span.end
        }){valid=false;}
        if marks.windows(2).any(|w|w[0].span.start==w[1].span.start){valid=false;}
        Self{module,alias:alias.to_owned(),target,marks,sites:BTreeMap::new(),valid,byte_reflections:BTreeMap::new(),editor_factory_expected:None,editor_factory_verified:None}
    }
    fn position(&self,location:Location,member:&str)->Option<Span>{
        let span=match location{Location::Exact(span)|Location::Constructor(span)|Location::BeforeName(span)=>span};
        let at=self.marks.binary_search_by_key(&span.start,|mark|mark.span.start).ok()?;
        let alias_at=match location{
            Location::Exact(_)=>at,
            Location::Constructor(_)=>{
                if self.marks.get(at)?.kind!=MarkKind::New{return None;}
                at.checked_add(1)?
            },
            Location::BeforeName(_)=>at.checked_sub(2)?,
        };
        let a=self.marks.get(alias_at)?;
        if !matches!(&a.kind,MarkKind::Ident(name)if name==&self.alias){return None;}
        let dot=self.marks.get(alias_at+1)?;
        let name=self.marks.get(alias_at+2)?;
        if dot.kind!=MarkKind::Dot||!matches!(&name.kind,MarkKind::Ident(name)if name==member){return None;}
        match location{
            Location::Exact(_)=>{if a.span!=span{return None;}},
            Location::Constructor(_)=>if name.span.end>span.end{return None;},
            Location::BeforeName(_)=>if name.span!=span{return None;},
        }
        Some(a.span)
    }
    pub(super) fn selected(&self,module:usize,alias:&str)->bool{self.module==module&&self.alias==alias&&self.valid}
    pub(super) fn record(&mut self,module:usize,alias:&str,target:usize,loc:Location,member:&str,role:&'static str,key:String){
        if module!=self.module||alias!=self.alias||!self.valid{return;}
        if target!=self.target{self.valid=false;return;}
        let Some(span)=self.position(loc,member)else{self.valid=false;return;};
        let entry=self.sites.entry((span.start,span.end)).or_default();
        // Multiple visits of the same original source site are allowed only
        // for identical target identities, e.g. ordinary checking of a
        // declaration twice or distinct read/write role at same token.
        if entry.iter().any(|old|old.role==role&&old.key!=key){self.valid=false;return;}
        entry.insert(Binding{role,key,target});
        if self.sites.len()>2048{self.valid=false;}
    }
    pub(super) fn record_byte_reflection(&mut self,id:ExprId,module:usize,callee:Span,argument:Span,raw:&str){
        if raw.len()>256||self.byte_reflections.len()>=2048{self.valid=false;return;}
        let site=ByteReflectionSite{module,callee,argument,raw:raw.to_owned()};
        if let Some(old)=self.byte_reflections.insert(id,site.clone()){if old!=site{self.valid=false;}}
    }
    /// The index is emitted by the actual editor expander, not recovered
    /// from a source span or guessed name. Only its first factory call is
    /// admitted, after the authoritative expression numbering pass.
    pub(super) fn note_editor_factory(&mut self,unit:&ModuleUnit,index:usize){
        if !self.valid||unit.id!=self.module{return;}
        let Some(Item::Fn(main))=unit.ast.items.get(index)else{return;};
        if main.name!="main"{return;}
        let Some(Stmt::Let{name,init,..})=main.body.as_ref().and_then(|b|b.stmts.first())else{return;};
        if name!="#editor_request"{return;}
        let ExprKind::Call{callee,args}=&init.kind else{return;};
        let ExprKind::Field{base,name:member}=&callee.kind else{return;};
        let ExprKind::Ident(alias)=&base.kind else{return;};
        if alias!=&self.alias{return;}
        if !args.is_empty()||!unit.source_file_aliases.contains(alias)||unit.aliases.get(alias)!=Some(&self.target){
            self.valid=false;return;
        }
        let mut imports=unit.ast.items.iter().filter_map(|item|{
            let Item::Import(import)=item else{return None;};
            let ImportPath::File(path)=&import.path else{return None;};
            let visible=import.alias.as_deref().or_else(||std::path::Path::new(path).file_stem()?.to_str())?;
            (visible==alias).then_some(import.span)
        });
        let Some(span)=imports.next()else{self.valid=false;return;};
        if imports.next().is_some()||span!=main.span||span!=init.span||span!=base.span||span!=callee.span{
            self.valid=false;return;
        }
        self.editor_factory_expected=Some(ExpectedEditorFactory{id:init.id,target:self.target,member:member.clone()});
    }
    /// Called only on an actual non-extern qualified call with checked
    /// target identity. Every other generated alias use follows the usual
    /// source-token proof and fails closed if it cannot be proven.
    pub(super) fn record_editor_factory_call(&mut self,id:ExprId,module:usize,alias:&str,target:usize,member:&str,key:&str)->bool{
        let Some(expected)=self.editor_factory_expected.as_ref()else{return false;};
        if expected.id!=id{return false;}
        if module!=self.module||alias!=self.alias||target!=expected.target
            ||member!=expected.member||key!=format!("m{target}::{member}"){
            self.valid=false;return true;
        }
        let binding=(id,Binding{role:"editor-generated-factory",key:key.to_owned(),target});
        if self.editor_factory_verified.as_ref().is_some_and(|old|old!=&binding){self.valid=false;}
        self.editor_factory_verified=Some(binding);true
    }
    pub(super) fn finish(self)->Evidence{
        let valid=self.valid&&(self.editor_factory_expected.is_none()||self.editor_factory_verified.is_some());
        Evidence{valid,sites:self.sites,byte_reflections:self.byte_reflections,editor_factory:self.editor_factory_verified}
    }
}
