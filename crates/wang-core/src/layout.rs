//! Logical data layout, independent of VM tags and the native calling convention.
use crate::checker::{CheckedProject, StructDef};
use crate::types::{FixedArrayElement, FixedFieldArray, FloatTy, IntTy, Type, UIntTy};
use crate::Diagnostic;
use serde::Serialize;
use sha2::{Digest, Sha256};

const MAX_WORDS: usize = 4;
const MAX_LOCAL_WORDS: usize = 8;
const MAX_RECORD_DEPTH: usize = 16;
const WORD_BYTES: u32 = 4;

/// The checker normalizes in-range literals at the destination. Computed
/// operands keep their own arithmetic width until packing, with no narrowing.
pub(crate) fn unsigned_operand(dest: UIntTy, ty: &Type) -> bool {
    matches!(ty, Type::UInt(src) if src.bits() <= dest.bits())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueFieldKind {
    Int32,
    Int64,
    Float32,
    Record,
    FixedArray(FixedElementLayout),
    UInt32,
    UInt64,
    /// Logical member only. Never copy this lane as plain bits.
    OwnedArcI64,
}

/// The physical element descriptor is issued only while resolving a field.
/// The nominal authorization remains on FieldLayout::declared. All internal
/// ranges use 32-bit words; byte getters agree with the logical layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedElementLayout {
    element: FixedArrayElement<()>,
    count: u8,
    stride_words: u8,
    align_words: u8,
}

impl FixedElementLayout {
    pub fn count(self) -> usize {
        usize::from(self.count)
    }

    pub fn stride(self) -> u32 {
        u32::from(self.stride_words) * WORD_BYTES
    }

    pub fn align(self) -> u32 {
        u32::from(self.align_words) * WORD_BYTES
    }

    fn covers(self, slot: ValueSlot) -> bool {
        let stride = usize::from(self.stride_words);
        let align = usize::from(self.align_words);
        matches!(align, 1 | 2)
            && stride > 0
            && stride % align == 0
            && self.count() > 0
            && slot.start % align == 0
            && slot.end <= MAX_WORDS
            && slot.words().len() == self.count() * stride
    }
}

pub(crate) fn arc_i64(ty: &Type) -> bool {
    matches!(ty, Type::Arc(payload) if **payload == Type::Int(IntTy::I64))
}

/// Exactly two checked owner masks. Bit i is a strong reference at word 2*i;
/// equal-width POD data never carries either permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnerShape {
    Tagged = 0b10,
    Pair = 0b11,
}

/// A proved interval within the private four-word carrier. Its range is not a
/// byte-storage API; neither backend may reinterpret a different layout here.
#[derive(Debug, Clone, Copy)]
pub struct ValueSlot {
    start: usize,
    end: usize,
    pub kind: ValueFieldKind,
}

impl ValueSlot {
    pub fn words(self) -> std::ops::Range<usize> {
        self.start..self.end
    }

    /// Equal width is not enough: signed and unsigned records use different
    /// projections even when their physical offsets are identical.
    pub(crate) fn matches_type(self, ty: &Type) -> bool {
        match (self.kind, ty) {
            (ValueFieldKind::Int32, Type::Int(IntTy::I32))
            | (ValueFieldKind::UInt32, Type::UInt(UIntTy::U32))
            | (ValueFieldKind::Float32, Type::Float(FloatTy::F32)) => self.words().len() == 1,
            (ValueFieldKind::FixedArray(shape), Type::FixedFieldArray(declared)) => {
                shape.element == declared.element.storage()
                    && shape.count() == declared.count()
                    && shape.covers(self)
            }
            (ValueFieldKind::Int64, Type::Int(IntTy::I64))
            | (ValueFieldKind::UInt64, Type::UInt(UIntTy::U64)) => {
                self.start % 2 == 0 && self.words().len() == 2
            }
            (ValueFieldKind::OwnedArcI64, _) => {
                matches!((self.start, self.end), (0, 2) | (2, 4)) && arc_i64(ty)
            }
            (ValueFieldKind::Record, Type::Struct(_)) => true,
            _ => false,
        }
    }

    pub fn fixed_element(self, index: usize) -> Option<Self> {
        let ValueFieldKind::FixedArray(shape) = self.kind else {
            return None;
        };
        if index >= shape.count() || !shape.covers(self) {
            return None;
        }
        let stride = usize::from(shape.stride_words);
        let start = self.start + index * stride;
        let kind = match shape.element {
            FixedArrayElement::Int32 => ValueFieldKind::Int32,
            FixedArrayElement::Int64 => ValueFieldKind::Int64,
            FixedArrayElement::UInt32 => ValueFieldKind::UInt32,
            FixedArrayElement::UInt64 => ValueFieldKind::UInt64,
            FixedArrayElement::Float32 => ValueFieldKind::Float32,
            FixedArrayElement::Record(()) => ValueFieldKind::Record,
        };
        Some(Self { start, end: start + stride, kind })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FieldLayout {
    pub name: String,
    pub type_id: String,
    pub offset: u32,
    pub size: u32,
    pub align: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nested_layout_hash: Option<String>,
    #[serde(skip)]
    pub(crate) register: ValueSlot,
    #[serde(skip)]
    declared: Type,
    // Derived while resolving a nominal child, never from a printed type or hash.
    #[serde(skip)]
    nested_pod: Option<bool>,
    #[serde(skip)]
    child_shape:Option<LocalWideShape>,
}

impl FieldLayout {
    /// A nominal child key is as significant as the shared word interval.
    pub(crate) fn checked_slot(&self, ty: &Type) -> Option<ValueSlot> {
        let slot = self.register;
        if &self.declared != ty || !slot.matches_type(ty) {
            return None;
        }
        if let ValueFieldKind::FixedArray(shape) = slot.kind {
            let child = matches!(shape.element, FixedArrayElement::Record(()));
            if shape.align() != self.align
                || shape.stride() * shape.count() as u32 != self.size
                || self.offset != slot.start as u32 * WORD_BYTES
                || self.nested_pod != child.then_some(true)
                || self.nested_layout_hash.is_some() != child
            {
                return None;
            }
        }
        Some(slot)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ValueLayout {
    pub size: u32,
    pub align: u32,
    pub fields: Vec<FieldLayout>,
}

impl ValueLayout {
    /// The source declaration is constrained when computing the layout. Recheck
    /// each interval and concrete type here before authorizing any ownership op.
    pub(crate) fn owner_shape(&self) -> Option<OwnerShape> {
        let [first, last] = self.fields.as_slice() else { return None };
        if (self.size, self.align) != (16, 8)
            || (last.offset, last.size, last.align) != (8, 8, 8)
            || last.register.words() != (2..4)
            || !matches!(last.checked_slot(&last.declared)?.kind, ValueFieldKind::OwnedArcI64)
            || first.offset != 0
        {
            return None;
        }
        let low = first.checked_slot(&first.declared)?;
        match (low.kind, first.size, first.align) {
            (ValueFieldKind::UInt32, 4, 4) if low.words() == (0..1) => Some(OwnerShape::Tagged),
            (ValueFieldKind::OwnedArcI64, 8, 8) if low.words() == (0..2) => Some(OwnerShape::Pair),
            _ => None,
        }
    }

    /// Separate private 20–32 byte local-only storage. This never
    /// authorizes the four-word carrier, nesting, call ABI or task payloads.
    pub fn is_local_wide(&self) -> bool { self.local_wide_mask().is_some() }

    pub(crate) fn local_wide_mask(&self) -> Option<LocalWideShape> {
        (self.size>16).then(||self.tree_shape()).flatten()
    }

    /// Complete scalar tree, including every nested payload mask and padding.
    /// Does not grant a public ABI or include fixed arrays / references.
    pub(crate) fn tree_shape(&self)->Option<LocalWideShape>{
        let fields=self.fields.iter().map(|f|{
            f.checked_slot(&f.declared)?;
            if f.offset!=f.register.words().start as u32*WORD_BYTES||f.size!=f.register.words().len() as u32*WORD_BYTES{return None;}
            let child=match f.register.kind{
                ValueFieldKind::Int32|ValueFieldKind::UInt32|ValueFieldKind::Float32 if f.size==4&&f.align==4=>None,
                ValueFieldKind::Int64|ValueFieldKind::UInt64 if f.size==8&&f.align==8=>None,
                ValueFieldKind::Record if f.nested_pod==Some(true)&&f.nested_layout_hash.is_some()=>Some(f.child_shape?),
                _=>return None,
            };
            Some((f.offset,f.size,f.align,child))
        }).collect::<Option<Vec<_>>>()?;
        checked_pod_tree_shape(fields,self.size,self.align)
    }

    /// Permission to copy checked fields as plain words, not a storage or ABI
    /// guarantee. New field kinds are non-POD until explicitly proved here.
    pub fn is_pod(&self) -> bool {
        !self.fields.is_empty()
            && self.fields.iter().all(|field| {
                let slot = field.register;
                if field.checked_slot(&field.declared).is_none()
                    || slot.start >= slot.end
                    || slot.end > MAX_WORDS
                    || field.offset != slot.start as u32 * WORD_BYTES
                    || field.size != slot.words().len() as u32 * WORD_BYTES
                    || field.offset + field.size > self.size
                {
                    return false;
                }
                match (slot.kind, field.nested_pod) {
                    (
                        ValueFieldKind::Int32
                        | ValueFieldKind::Int64
                        | ValueFieldKind::UInt32
                        | ValueFieldKind::Float32
                        | ValueFieldKind::UInt64,
                        None,
                    ) => field.nested_layout_hash.is_none(),
                    // checked_slot proved child POD, layout and stride for arrays.
                    (ValueFieldKind::FixedArray(_), _) => true,
                    (ValueFieldKind::Record, Some(true)) => field.nested_layout_hash.is_some(),
                    _ => false,
                }
            })
    }

    /// Structural fingerprint, not nominal identity or serialization authority.
    pub fn fingerprint(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"wang-layout/1:le\0");
        h.update(self.size.to_le_bytes());
        h.update(self.align.to_le_bytes());
        for f in &self.fields {
            // For nested records, hash the child shape instead of the
            // loader-local nominal key. Flat field hashes are unchanged.
            // [Child; 1] must remain distinct from Child even when all
            // physical dimensions coincide. No loader key enters this hash.
            let grouped;
            let type_shape = match (f.register.kind, f.nested_layout_hash.as_ref()) {
                (ValueFieldKind::FixedArray(shape), Some(hash)) => {
                    grouped = format!("fixed-array<{hash},{}>", shape.count());
                    &grouped
                }
                (_, Some(hash)) => hash,
                (_, None) => &f.type_id,
            };
            for text in [&f.name, type_shape] {
                h.update((text.len() as u64).to_le_bytes());
                h.update(text.as_bytes());
            }
            h.update(f.offset.to_le_bytes());
            h.update(f.size.to_le_bytes());
            h.update(f.align.to_le_bytes());
        }
        format!("sha256:{:x}", h.finalize())
    }
}

fn resolve_pod<'a>(
    project: &'a CheckedProject,
    key: &str,
    field: &str,
    path: &mut Vec<&'a str>,
) -> Result<ValueLayout, String> {
    let def = project.structs.get(key).ok_or("missing value record definition")?;
    let child = resolve(project, def, path)?;
    if !child.is_pod() && !child.is_local_wide() {
        return Err(format!("field {field} cannot embed {} record", if child.is_local_wide() { "a wide local" } else { "an owning" }));
    }
    Ok(child)
}

fn resolve_fixed<'a>(
    project: &'a CheckedProject,
    field: &str,
    shape: &FixedFieldArray,
    path: &mut Vec<&'a str>,
) -> Result<(FixedElementLayout, Option<String>), String> {
    let (size, align, hash) = match &shape.element {
        FixedArrayElement::Int32 | FixedArrayElement::UInt32 | FixedArrayElement::Float32 => {
            (WORD_BYTES, WORD_BYTES, None)
        }
        FixedArrayElement::Int64 | FixedArrayElement::UInt64 => (8, 8, None),
        FixedArrayElement::Record(key) => {
            let child = resolve_pod(project, key, field, path)?;
            if child.size>16{return Err(format!("field {field} cannot embed a wide record in an inline array"));}
            (child.size, child.align, Some(child.fingerprint()))
        }
    };
    // Each resolved child already includes its own tail padding. No caller
    // may compress that interval or align the field to the carrier width.
    let physical = FixedElementLayout {
        element: shape.element.storage(),
        count: shape.count() as u8,
        stride_words: (size / WORD_BYTES) as u8,
        align_words: (align / WORD_BYTES) as u8,
    };
    Ok((physical, hash))
}

fn resolve<'a>(
    project: &'a CheckedProject,
    def: &'a StructDef,
    path: &mut Vec<&'a str>,
) -> Result<ValueLayout, String> {
    if !def.is_value {
        return Err(format!("{} is a class; object layout is opaque", def.name));
    }
    if path.contains(&def.key.as_str()) {
        return Err(format!("recursive value struct layout at {}", def.name));
    }
    if path.len() == MAX_RECORD_DEPTH {
        return Err(format!(
            "nested value structs exceed {MAX_RECORD_DEPTH} levels"
        ));
    }
    if !(1..=MAX_LOCAL_WORDS).contains(&def.fields.len()) {
        return Err("a value struct requires 1 to 8 fields (1 to 4 for the small carrier)".into());
    }
    let may_wide=tree_decl(def);
    let max_words=if may_wide{MAX_LOCAL_WORDS}else{MAX_WORDS};
    path.push(&def.key);
    let mut fields = Vec::with_capacity(def.fields.len());
    let mut next_word: usize = 0;
    let mut align_words: usize = 1;
    for (name, ty, _) in &def.fields {
        let mut nested_pod = None;
        let mut child_shape=None;
        let (kind, size, align, nested_layout_hash) = match ty {
            Type::Int(IntTy::I32) => (ValueFieldKind::Int32, WORD_BYTES, WORD_BYTES, None),
            Type::Int(IntTy::I64) => (ValueFieldKind::Int64, 8, 8, None),
            Type::UInt(UIntTy::U32) => (ValueFieldKind::UInt32, WORD_BYTES, WORD_BYTES, None),
            Type::UInt(UIntTy::U64) => (ValueFieldKind::UInt64, 8, 8, None),
            ty if arc_i64(ty)
                && !def.is_pub
                && def.type_params.is_empty()
                && def.generic_instance.is_none()
                && matches!(def.fields.as_slice(), [(_, low, _), (_, high, _)]
                    if arc_i64(high) && (arc_i64(low) || *low == Type::UInt(UIntTy::U32))) =>
            {
                (ValueFieldKind::OwnedArcI64, 8, 8, None)
            }
            Type::Float(FloatTy::F32) => (ValueFieldKind::Float32, WORD_BYTES, WORD_BYTES, None),
            Type::FixedFieldArray(shape) => {
                let (element, hash) = resolve_fixed(project, name, shape, path)?;
                if matches!(element.element, FixedArrayElement::Record(())) {
                    nested_pod = Some(true);
                }
                (
                    ValueFieldKind::FixedArray(element),
                    element.stride() * element.count() as u32,
                    element.align(),
                    hash,
                )
            }
            Type::Struct(key) if project.structs.get(key).is_some_and(|d| d.is_value) => {
                let child = resolve_pod(project, key, name, path)?;
                nested_pod = Some(true);
                child_shape=child.tree_shape();
                (
                    ValueFieldKind::Record,
                    child.size,
                    child.align,
                    Some(child.fingerprint()),
                )
            }
            _ => {
                return Err(format!(
                    "field {name} requires int32, int64, uint32, float32, uint64, a POD record or an inline array of those"
                ))
            }
        };
        // Scalar and child layouts are 1- or 2-word aligned. The child size
        // includes its own tail padding, never free space for the next field.
        let field_align = (align / WORD_BYTES) as usize;
        align_words = align_words.max(field_align);
        next_word = next_word.next_multiple_of(field_align);
        let end_word = next_word + (size / WORD_BYTES) as usize;
        if end_word > max_words {
            if may_wide {
                return Err(format!("wide local value struct {} exceeds 32 bytes including alignment at field {name}",def.name));
            }
            if align_words > 1 {
                return Err(format!(
                    "value struct {} exceeds 16 bytes including alignment at field {name}",
                    def.name
                ));
            }
            return Err(format!(
                "value struct {} exceeds 4 scalar leaves at field {name}",
                def.name
            ));
        }
        fields.push(FieldLayout {
            name: name.clone(),
            type_id: ty.key(),
            offset: next_word as u32 * WORD_BYTES,
            size,
            align,
            declared: ty.clone(),
            nested_pod,
            nested_layout_hash,
            child_shape,
            register: ValueSlot {
                start: next_word,
                end: end_word,
                kind,
            },
        });
        next_word = end_word;
    }
    path.pop();
    let layout=ValueLayout {
        size:next_word.next_multiple_of(align_words) as u32*WORD_BYTES,
        align:align_words as u32*WORD_BYTES,fields,
    };
    if layout.size>16&&(!may_wide||layout.tree_shape().is_none()){
        return Err("wide local value struct requires a private concrete all-scalar POD tree within 32 bytes, without inline arrays, ownership, annotations or generics".into());
    }
    Ok(layout)
}

/// Authenticate the natural flat scalar layout, including padding. Required
/// bits are payload words only: alignment holes and tail padding are zero
/// and cannot be initialized by a field write.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(crate) struct LocalWideShape {
    pub(crate) words: usize,
    pub(crate) required: u16,
    pub(crate) pairs: u16,
}
pub(crate) fn checked_pod_tree_shape(
    fields:impl IntoIterator<Item=(u32,u32,u32,Option<LocalWideShape>)>,size:u32,align:u32,
)->Option<LocalWideShape>{
    if !(4..=32).contains(&size)||size%4!=0||!matches!(align,4|8){return None;}
    let (mut end,mut max_align,mut count,mut required,mut pairs)=(0u32,4u32,0usize,0u16,0u16);
    for(offset,width,field_align,child)in fields{
        count+=1;
        if count>MAX_LOCAL_WORDS||!matches!(field_align,4|8)||width==0||width%field_align!=0||offset!=end.next_multiple_of(field_align){return None;}
        end=offset.checked_add(width)?;if end>size{return None;}
        max_align=max_align.max(field_align);
        let (mask,pair)=if let Some(child)=child{
            if child.words!=width as usize/4||child.required==0||child.required&!((1u16<<child.words)-1)!=0{return None;}
            (child.required,child.pairs)
        }else{
            if !matches!((width,field_align),(4,4)|(8,8)){return None;}
            ((1u16<<(width/4))-1,if width==8{1}else{0})
        };
        let shift=offset/4;
        let m=mask<<shift;let p=pair<<shift;
        if required&m!=0||p&!0x55!=0{return None;}
        required|=m;pairs|=p;
    }
    (count>0&&max_align==align&&end.next_multiple_of(max_align)==size).then_some(LocalWideShape{words:size as usize/4,required,pairs})
}
fn tree_decl(def:&StructDef)->bool{
    def.is_value&&!def.is_pub&&def.generic_instance.is_none()&&def.type_params.is_empty()&&def.annotations.is_empty()
        &&def.fields.iter().all(|(_,ty,_)|matches!(ty,Type::Int(IntTy::I32|IntTy::I64)|Type::UInt(UIntTy::U32|UIntTy::U64)|Type::Float(FloatTy::F32)|Type::Struct(_)))
}
pub(crate) fn checked_wide_scalar_mask(
    fields: impl IntoIterator<Item=(u32,u32,u32)>, size: u32, align: u32,
) -> Option<LocalWideShape> {
    if !(20..=32).contains(&size) || size % 4 != 0 || !matches!(align,4|8) { return None; }
    let mut end = 0u32;
    let mut max_align = 4u32;
    let mut count = 0usize;
    let mut mask = 0u16;
    let mut pairs = 0u16;
    for (offset, width, field_align) in fields {
        count += 1;
        if count > MAX_LOCAL_WORDS || !matches!((width,field_align),(4,4)|(8,8)) { return None; }
        if offset != end.next_multiple_of(field_align) { return None; }
        end = offset.checked_add(width)?;
        if end > size { return None; }
        max_align = max_align.max(field_align);
        mask |= ((1u16 << (width / 4)) - 1) << (offset / 4);
        if width==8 { pairs |= 1u16 << (offset/4); }
    }
    (count >= 3 && max_align == align && end.next_multiple_of(max_align) == size)
        .then_some(LocalWideShape { words: size as usize /4, required: mask, pairs })
}

/// Pre-layout checker guard for exact flat scalar declarations. A malformed
/// or overlarge declaration is still rejected by full layout resolution.
pub(crate) fn declared_wide_local(def: &StructDef) -> bool {
    if !def.is_value { return false; }
    if def.fields.len() > MAX_WORDS { return true; }
    let mut end = 0u32;
    let mut align = 4u32;
    for (_, ty, _) in &def.fields {
        let width = match ty {
            Type::Int(IntTy::I32) | Type::UInt(UIntTy::U32) | Type::Float(FloatTy::F32) => 4,
            Type::Int(IntTy::I64) | Type::UInt(UIntTy::U64) => 8,
            _ => return false,
        };
        end = end.next_multiple_of(width) + width;
        align = align.max(width);
    }
    end.next_multiple_of(align) > 16
}

/// Exact pre-layout eligibility for generic private by-value copying.
/// A declaration must already be a concrete non-exported flat scalar record.
pub(crate) fn declared_flat_wide_pod(def:&StructDef)->bool{
    if !def.is_value||def.is_pub||def.generic_instance.is_some()||!def.type_params.is_empty()
        ||!def.annotations.is_empty()||!(3..=MAX_LOCAL_WORDS).contains(&def.fields.len()){return false;}
    let mut end=0u32;let mut align=4u32;
    for (_,ty,_) in &def.fields{
        let width=match ty{
            Type::Int(IntTy::I32)|Type::UInt(UIntTy::U32)|Type::Float(FloatTy::F32)=>4,
            Type::Int(IntTy::I64)|Type::UInt(UIntTy::U64)=>8,
            _=>return false,
        };
        end=end.next_multiple_of(width)+width;
        align=align.max(width);
    }
    (20..=32).contains(&end.next_multiple_of(align))
}

fn checked_wide_copy_instance(project:&CheckedProject,function:&crate::checker::FnDef)->bool{
    if !crate::checker::is_wide_copy_instance_name(&function.name){return false;}
    let Some(origin)=function.generic_instance.as_ref() else{return false;};
    let Some(template)=project.functions.get(&origin.template) else{return false;};
    if !crate::checker::is_wide_copy_template(template)||template.type_params.len()!=origin.concrete_types.len()
        ||function.params.len()!=template.params.len()||function.module!=template.module{return false;}
    let substitute=|ty:&Type|match ty{
        Type::GenericSlot{declaration,ordinal} if declaration==&template.key=>origin.concrete_types.get(*ordinal),
        _=>None,
    };
    if substitute(&template.ret)!=Some(&function.ret){return false;}
    if !function.params.iter().zip(&template.params).all(|((actual_name,actual),(name,ty))|
        actual_name==name&&substitute(ty).unwrap_or(ty)==actual){return false;}
    let wide=|ty:&Type|matches!(ty,Type::Struct(key) if project.structs.get(key).is_some_and(declared_flat_wide_pod)
        &&project.value_layout(key).is_some_and(ValueLayout::is_local_wide));
    origin.concrete_types.iter().any(wide)&&origin.concrete_types.iter().all(|ty|
        wide(ty)||matches!(ty,Type::Bool|Type::Int(_)|Type::UInt(_)|Type::Float(_)))
}

pub(crate) fn check(project: &mut CheckedProject) -> Vec<Diagnostic> {
    let mut defs: Vec<_> = project.structs.values()
        .filter(|d| d.is_value && d.type_params.is_empty())
        .collect();
    defs.sort_by_key(|d| &d.key);
    let mut diagnostics = Vec::new();
    for def in defs {
        match resolve(project, def, &mut Vec::new()) {
            Ok(layout) => {
                project.value_layouts.insert(def.key.clone(), layout);
            }
            Err(message) => diagnostics.push(Diagnostic::error_code(
                Some(project.modules[def.module].source.clone()),
                def.span,
                "E_VALUE_LAYOUT",
                message,
            )),
        }
    }
    let roots=project.value_layouts.iter().filter(|(_,l)|l.is_local_wide()&&l.fields.iter().any(|f|f.register.kind==ValueFieldKind::Record)).map(|(k,_)|k.clone()).collect::<Vec<_>>();
    let mut pending=roots;let mut trees=std::collections::HashSet::new();
    while let Some(key)=pending.pop(){
        if !trees.insert(key.clone()){continue;}
        let def=&project.structs[&key];
        if !tree_decl(def)||project.value_layout(&key).and_then(ValueLayout::tree_shape).is_none(){
            diagnostics.push(Diagnostic::error_code(Some(project.modules[def.module].source.clone()),def.span,"E_VALUE_LAYOUT","private nested POD tree requires private concrete scalar-only descendants"));
        }
        for (_,ty,_) in &def.fields{if let Type::Struct(child)=ty{pending.push(child.clone());}}
    }
    project.private_pod_tree_types=trees;
    for def in project.structs.values(){
        if !project.is_private_pod_tree(&def.key)&&def.fields.iter().any(|(_,ty,_)|match ty{
            Type::Struct(key)=>project.is_private_pod_tree(key),
            Type::FixedFieldArray(a)=>matches!(&a.element,FixedArrayElement::Record(key) if project.is_private_pod_tree(key)),
            _=>false,
        }){
            diagnostics.push(Diagnostic::error_code(Some(project.modules[def.module].source.clone()),def.span,"E_VALUE_LAYOUT","private POD tree type cannot enter unrelated record storage"));
        }
    }
    // Wide records can cross only an explicitly checked private ordinary by-value call boundary; never expose the storage address through public/global/foreign ABI.
    let wide = |ty: &Type| matches!(ty, Type::Struct(key) if project.is_private_pod_tree(key)||project.value_layout(key).is_some_and(ValueLayout::is_local_wide));
    let mut functions: Vec<_> = project.functions.values().collect();
    functions.sort_by(|a, b| a.key.cmp(&b.key));
    for function in functions {
        if function.is_async{
            if let Some(mut body)=function.body.clone(){
                let mut used=false;crate::ast::visit_block_mut(&mut body,&mut |expr|{used|=project.types.get(expr.id as usize).is_some_and(|t|matches!(t,Type::Struct(key) if project.is_private_pod_tree(key)));});
                if used{diagnostics.push(Diagnostic::error_code(Some(project.modules[function.module].source.clone()),function.span,"E_VALUE_LAYOUT","private POD tree cannot enter async storage"));}
            }
        }
        if wide(&function.ret) || function.params.iter().any(|(_, ty)| wide(ty)) {
            let scalar=|ty:&Type|matches!(ty,Type::Bool|Type::Int(_)|Type::UInt(_)|Type::Float(_));
            let private= !function.is_pub && !function.is_async && !function.is_extern && function.body.is_some() &&
                function.key==format!("m{}::{}",function.module,function.name)&&function.name!="main"&&
                ((!function.name.starts_with('$')&&function.generic_instance.is_none())||checked_wide_copy_instance(project,function))&&
                function.type_params.is_empty()&&function.annotations.is_empty()&&function.take_params.is_empty()&&function.mutable_params.is_empty()&&
                (function.ret==Type::Void||scalar(&function.ret)||wide(&function.ret))&&function.params.iter().all(|(_,ty)|scalar(ty)||wide(ty));
            if private{continue;}
            diagnostics.push(Diagnostic::error_code(Some(project.modules[function.module].source.clone()), function.span,
                "E_VALUE_LAYOUT", "wide POD structs cross only checked private ordinary synchronous by-value function boundaries with scalar or wide POD arguments and result"));
        }
    }
    let mut globals: Vec<_> = project.globals.iter().collect();
    globals.sort_by(|(a, _), (b, _)| a.cmp(b));
    for (_, global) in globals {
        if wide(&global.ty) {
            diagnostics.push(Diagnostic::error_code(Some(project.modules[global.module].source.clone()), global.span,
                "E_VALUE_LAYOUT", "wide local value structs cannot escape into global storage"));
        }
    }
    diagnostics
}
