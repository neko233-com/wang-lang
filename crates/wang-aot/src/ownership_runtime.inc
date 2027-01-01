/* Local integer handles. Strong and weak owners share one control block.
 * Operations serialized by a shared lock are atomic across task workers. */
/* The view prefix is unchanged. Only statically checked heap-class
 * carriers enter these operations; ordinary/stack WangObj views never do. */
typedef struct OwnDropNode {
    struct OwnDropNode *next;
    void *owner;
    slot_t payload;
    int kind;
} OwnDropNode;
typedef struct OwnClass {
    WangObj view;
    int64_t strong;
    uint64_t fields; /* two bits/slot, version-checked */
    unsigned descriptor_version;
    OwnDropNode drop;
} OwnClass;
typedef struct OwnCell {
    int64_t strong, weak;
    slot_t value;
    int class_payload, dropping;
    OwnDropNode drop;
} OwnCell;
typedef struct OwnFrame {
    int64_t owners, refs, len, cap;
    slot_t *slots;
    int ended;
} OwnFrame;
typedef struct OwnRef {
    OwnFrame *frame;
    int64_t index;
} OwnRef;
#if defined(_WIN32)
static void *own_lock;
static void own_enter(void) { AcquireSRWLockExclusive(&own_lock); }
static void own_leave(void) { ReleaseSRWLockExclusive(&own_lock); }
#else
static pthread_mutex_t own_lock = PTHREAD_MUTEX_INITIALIZER;
static void own_enter(void) { pthread_mutex_lock(&own_lock); }
static void own_leave(void) { pthread_mutex_unlock(&own_lock); }
#endif
#define OWN_FAIL(msg) wang_fail(msg, sizeof(msg) - 1)

/* Compiler-only ABI: 236 construct, 237 retain, 238 release,
 * 239 wrap class, 244 acquire independent class from a live Rc wrapper.
 * Descriptor ABI 1: version in bits 56..63, count in bits 0..7,
 * two-bit field kinds in bits 8..39, remaining bits reserved zero.
 * ABI 2: identical packing; at least one kind 3 checked owning List edge.
 * ABI 1 continues to reject kind 3. No raw pointer inference or old view
 * suffix reuse. ABI 2 is emitted only with a separately verified provider
 * and distinct class-new/list-field-store symbols. Legacy op236 is V1 only. */
static void own_drop_push(OwnDropNode **work, OwnDropNode *node, void *owner, int kind, slot_t payload) {
    node->owner=owner; node->kind=kind; node->payload=payload;
    node->next=*work; *work=node;
}
static int own_class_retain_locked(OwnClass *c) {
    if (!c || c->strong<=0 || c->strong==INT64_MAX) return 0;
    ++c->strong; return 1;
}
static int own_class_retain(OwnClass *c) {
    if (!c) return 1;
    own_enter(); int ok=own_class_retain_locked(c); own_leave();
    if (!ok) OWN_FAIL("class ownership: invalid retain");
    return ok;
}
static void own_class_release_enqueue(OwnClass *c, OwnDropNode **work) {
    if (!c) return;
    own_enter();
    if (c->strong<=0) { own_leave(); OWN_FAIL("class ownership: invalid release"); return; }
    if (!--c->strong) own_drop_push(work,&c->drop,c,1,0);
    own_leave();
}
static void own_cell_release_enqueue(OwnCell *c, OwnDropNode **work) {
    if (!c) return;
    own_enter();
    if (c->strong<=0) { own_leave(); OWN_FAIL("ownership: invalid strong release"); return; }
    if (!--c->strong) {
        slot_t payload=c->value; c->value=0;
        if (c->class_payload) {
            /* Last weak cannot free the block while its detached payload is
             * still being retired outside this lock. No weak resurrection. */
            c->dropping=1; own_drop_push(work,&c->drop,c,2,payload);
        }
    }
    int dead=!c->strong&&!c->weak&&!c->dropping;
    own_leave(); if (dead) t_free(c);
}
/* Collection declarations are below the arena allocator helpers. Their
 * last-owner retirement joins the same intrusive, allocation-free worklist. */
#define OWN_COLLECTION_LIST 1
#define OWN_COLLECTION_MAP 2
static void own_collection_release_enqueue(slot_t raw, int64_t expected_kind, OwnDropNode **work);
static void own_collection_drop_detached(void *owner, OwnDropNode **work);
static void own_collection_destroy_detached(void *owner);
static void own_drop_drain(OwnDropNode *work) {
    /* Pending nodes are already dead, intrusive and allocation-free. Each
     * edge is retired once, even on deeply nested owned class trees. */
    while (work) {
        OwnDropNode *node=work; work=node->next;
        if (node->kind==1) {
            OwnClass *c=(OwnClass *)node->owner;
            for (int64_t i=c->view.field_count;i>0;--i) {
                unsigned kind=(unsigned)((c->fields>>(2*(i-1)))&3u);
                slot_t value=c->view.slots[i-1]; c->view.slots[i-1]=0;
                if (kind==1) own_cell_release_enqueue((OwnCell *)(intptr_t)value,&work);
                else if (kind==2) own_class_release_enqueue((OwnClass *)(intptr_t)value,&work);
                else if (kind==3) {
                    if (c->descriptor_version!=2) { OWN_FAIL("class ownership: invalid list field version"); }
                    else own_collection_release_enqueue(value,OWN_COLLECTION_LIST,&work);
                }
            }
            if (c->view.slots) t_free(c->view.slots); t_free(c);
        } else if (node->kind==2) {
            OwnCell *c=(OwnCell *)node->owner;slot_t payload=node->payload;
            /* The continuation below all newly detached children preserves
             * the inflight guard until the complete payload drop finishes. */
            own_drop_push(&work,node,c,3,0);
            own_class_release_enqueue((OwnClass *)(intptr_t)payload,&work);
        } else if (node->kind==3) {
            OwnCell *c=(OwnCell *)node->owner;
            own_enter();c->dropping=0;int dead=!c->strong&&!c->weak;own_leave();
            if (dead) t_free(c);
        } else if (node->kind==4) {
            own_collection_drop_detached(node->owner,&work);
        } else if (node->kind==5) {
            own_collection_destroy_detached(node->owner);
        } else {
            OWN_FAIL("class ownership: invalid drop node");return;
        }
    }
}
static int own_class_descriptor(slot_t nominal,slot_t encoded,unsigned *version_out,unsigned *count_out,uint64_t *fields_out) {
    uint64_t bits=(uint64_t)encoded; unsigned count=(unsigned)(bits&255u);
    unsigned version=(unsigned)(bits>>56);
    uint64_t fields=(bits>>8)&0xFFFFFFFFFFFFULL;
    if ((version!=1&&version!=2) || !nominal || !count || count>16 || (fields>>(2*count))) { OWN_FAIL("class ownership: invalid descriptor"); return 0; }
    unsigned lists=0;
    for (unsigned i=0;i<count;++i) if (((fields>>(2*i))&3u)==3u) ++lists;
    if(version==1&&lists){OWN_FAIL("class ownership: invalid field kind");return 0;}
    if(version==2&&!lists){OWN_FAIL("class ownership: missing list field");return 0;}
    *version_out=version;*count_out=count;*fields_out=fields;
    return 1;
}
static slot_t own_class_new(slot_t nominal,slot_t encoded,unsigned expected_version) {
    unsigned version=0,count=0;uint64_t fields=0;
    // The legacy channel never accepts ABI2, even in a provider that has
    // both implementations. Refuse before descriptor allocation/inspection.
    if(((uint64_t)encoded>>56)!=expected_version){OWN_FAIL("class ownership: invalid descriptor");return 0;}
    if(!own_class_descriptor(nominal,encoded,&version,&count,&fields))return 0;
    OwnClass *c=(OwnClass *)t_alloc(sizeof(*c));
    if (!c) { OWN_FAIL("class ownership: allocation failed"); return 0; }
    t_zero(c,sizeof(*c)); c->view.slots=(slot_t *)t_alloc((uint64_t)count*sizeof(slot_t));
    if (!c->view.slots) { t_free(c); OWN_FAIL("class ownership: allocation failed"); return 0; }
    t_zero(c->view.slots,(uint64_t)count*sizeof(slot_t));
    c->view.field_count=count; c->view.type_id=nominal; c->fields=fields; c->descriptor_version=version; c->strong=1;
    return (intptr_t)c;
}
static slot_t own_cell_new(slot_t value,int class_payload) {
    OwnCell *cell=(OwnCell *)t_alloc(sizeof(*cell));
    if (!cell) { OWN_FAIL("ownership: allocation failed"); return 0; }
    t_zero(cell,sizeof(*cell));
    if (class_payload && !value) { t_free(cell);OWN_FAIL("class ownership: empty payload");return 0; }
    if (class_payload && !own_class_retain((OwnClass *)(intptr_t)value)) { t_free(cell);return 0; }
    cell->strong=1;cell->value=value;cell->class_payload=class_payload;
    return (intptr_t)cell;
}

/* Only the slot array uses this allocator. The freestanding Wang heap
 * does not recycle large buffers. Keep even the first 16/32 slots on
 * the same heap as their successors; never infer ownership from size. */
#if defined(_WIN64) && defined(WANG_FREESTANDING)
extern void *GetProcessHeap(void);
extern void *HeapAlloc(void *heap, unsigned long flags, uint64_t bytes);
extern int HeapFree(void *heap, unsigned long flags, void *p);

static slot_t *own_slots_new(uint64_t bytes) {
    void *heap = GetProcessHeap();
    return heap ? (slot_t *)HeapAlloc(heap, 0, bytes) : 0;
}

static int own_slots_release(slot_t *p) {
    void *heap = GetProcessHeap();
    return heap && HeapFree(heap, 0, p);
}
#else
static slot_t *own_slots_new(uint64_t bytes) {
    return (slot_t *)t_alloc(bytes);
}

static int own_slots_release(slot_t *p) {
    t_free(p);
    return 1;
}
#endif

/* Bound both signed doubling and byte count before multiplication. */
static int64_t own_slots_next(int64_t cap) {
    const uint64_t max_slots = ((uint64_t)-1 >> 1) / sizeof(slot_t);
    if ((uint64_t)cap > max_slots / 2) return 0;
    return cap ? cap * 2 : 16;
}

/* Compiler-only class-container ABI. The owned wrapper is never a raw
 * WangSeq/WangMap; only checked AOT methods borrow the exact view. Views
 * contain one strong OwnClass reference per occupied value, never arbitrary
 * raw pointer slots. Distinct operation numbers cannot enter old arena ABI. */
typedef struct OwnCollection {
    int64_t strong, kind;
    slot_t view;
    OwnDropNode drop;
} OwnCollection;
typedef struct OwnCollectionWrite {
    uint64_t version; /* exactly 1 */
    slot_t key, value, mode; /* list: index/mode 0=set,1=insert; map key/tag */
} OwnCollectionWrite;
static OwnCollection *own_collection_exact(slot_t raw, int64_t kind) {
    OwnCollection *c=(OwnCollection *)(intptr_t)raw;
    if (!c || !c->view || c->strong<=0 || (c->kind!=OWN_COLLECTION_LIST&&c->kind!=OWN_COLLECTION_MAP) || (kind&&c->kind!=kind)) {
        OWN_FAIL("class collection: invalid owner or kind");return 0;
    }
    return c;
}
static slot_t own_collection_new(int64_t kind) {
    if (kind!=OWN_COLLECTION_LIST&&kind!=OWN_COLLECTION_MAP) { OWN_FAIL("class collection: invalid kind");return 0; }
    OwnCollection *c=(OwnCollection *)t_alloc(sizeof(*c));
    if (!c) { OWN_FAIL("collection allocation failed");return 0; }
    c->view=kind==OWN_COLLECTION_LIST?wang_list_new():wang_map_new();
    if (!c->view) { t_free(c);OWN_FAIL("collection allocation failed");return 0; }
    c->strong=1;c->kind=kind; t_zero(&c->drop,sizeof(c->drop));return (slot_t)(intptr_t)c;
}
static void own_collection_detach(OwnCollection *c,OwnDropNode **work) {
    if (c->kind==OWN_COLLECTION_LIST) {
        WangSeq *s=(WangSeq *)(intptr_t)c->view;
        int64_t n=s->len;s->len=0;s->head=0;
        for(int64_t i=0;i<n;++i){slot_t value=s->items[i];s->items[i]=0;own_class_release_enqueue((OwnClass *)(intptr_t)value,work);}
    } else {
        WangMap *m=(WangMap *)(intptr_t)c->view;
        for(int64_t i=0;i<m->len;++i){slot_t value=m->entries[i].val;m->entries[i].val=0;own_class_release_enqueue((OwnClass *)(intptr_t)value,work);}
        wang_map_clear(c->view);
    }
}
static void own_collection_clear(OwnCollection *c) {
    OwnDropNode *work=0;own_collection_detach(c,&work);own_drop_drain(work);
}
static void own_collection_drop_detached(void *owner,OwnDropNode **work) {
    OwnCollection *c=(OwnCollection *)owner;
    // Continuation below detached children preserves existing last-owner
    // release order (child retirement before freeing backing storage).
    own_drop_push(work,&c->drop,c,5,0);
    own_collection_detach(c,work);
}
static void own_collection_destroy_detached(void *owner) {
    OwnCollection *c=(OwnCollection *)owner;
    if(c->kind==OWN_COLLECTION_LIST)wang_list_free(c->view);else wang_map_free(c->view);
    c->view=0;t_free(c);
}
static slot_t own_collection_retain(slot_t raw) {
    if (!raw) return 0;
    OwnCollection *c=(OwnCollection *)(intptr_t)raw;
    own_enter();int ok=c->strong>0&&c->strong<INT64_MAX&&(c->kind==OWN_COLLECTION_LIST||c->kind==OWN_COLLECTION_MAP);if(ok)++c->strong;own_leave();
    if (!ok) { OWN_FAIL("class collection: invalid retain");return 0; }return raw;
}
static void own_collection_release_enqueue(slot_t raw,int64_t expected_kind,OwnDropNode **work) {
    if (!raw) return;
    OwnCollection *c=(OwnCollection *)(intptr_t)raw;
    own_enter();int ok=c->strong>0&&(c->kind==OWN_COLLECTION_LIST||c->kind==OWN_COLLECTION_MAP)&&(!expected_kind||c->kind==expected_kind);
    if(ok&&!--c->strong)own_drop_push(work,&c->drop,c,4,0);
    own_leave();
    if (!ok) OWN_FAIL("class collection: invalid release");
}
static void own_collection_release(slot_t raw) {
    OwnDropNode *work=0;own_collection_release_enqueue(raw,0,&work);own_drop_drain(work);
}
static int own_collection_value(slot_t raw) {
    if (!raw) { OWN_FAIL("class collection: missing class value");return 0; }
    return own_class_retain((OwnClass *)(intptr_t)raw);
}
static void own_collection_replace(slot_t *slot,slot_t value) {
    slot_t old=*slot;*slot=value;OwnDropNode*work=0;own_class_release_enqueue((OwnClass *)(intptr_t)old,&work);own_drop_drain(work);
}
static slot_t own_collection_list_write(OwnCollection *c,slot_t key,slot_t value,int64_t mode) {
    WangSeq *s=(WangSeq *)(intptr_t)c->view;
    if (mode==2) key=s->len; /* Push */
    if (key<0||key>s->len||(!mode&&key==s->len)||mode<0||mode>2) { OWN_FAIL("[E_TRAP_BOUNDS] class list index out of bounds");return 0; }
    if (mode&&!t_seq_grow(s)) return 0;
    if (!own_collection_value(value)) return 0;
    if (!mode) own_collection_replace(&s->items[key],value);
    else { for(int64_t i=s->len;i>key;--i)s->items[i]=s->items[i-1];s->items[key]=value;++s->len; }
    return 1;
}
static slot_t own_collection_map_write(OwnCollection *c,slot_t key,slot_t value,int64_t tag) {
    WangMap *m=(WangMap *)(intptr_t)c->view;
    // Checked Map key families: canonical scalar slot or copied string.
    if ((tag!=0&&tag!=1)||(m->len&&m->key_tag!=tag)) { OWN_FAIL("class collection: invalid map key carrier");return 0; }
    int64_t hit=t_map_find(m,key,tag);
    if(hit>=0){if(!own_collection_value(value))return 0;own_collection_replace(&m->entries[hit].val,value);return 1;}
    TWangStr *copy=0;
    if(tag==1){const TWangStr *src=(const TWangStr *)(intptr_t)key;if(!src||(t_u64)src->len>(t_u64)INT64_MAX-1u){OWN_FAIL("class collection: invalid map string key");return 0;}
        copy=t_wstr_new(src->data,(int64_t)src->len);if(!copy){OWN_FAIL("collection allocation failed");return 0;}}
    if(!t_map_reserve_insert(m)){if(copy){t_free(copy->data);t_free(copy);}OWN_FAIL("collection allocation failed");return 0;}
    if(!own_collection_value(value)){if(copy){t_free(copy->data);t_free(copy);}return 0;}
    if(t_map_insert_full(m,copy?(slot_t)(intptr_t)copy:key,value,tag,copy!=0)<0){if(copy){t_free(copy->data);t_free(copy);}OwnDropNode*work=0;own_class_release_enqueue((OwnClass *)(intptr_t)value,&work);own_drop_drain(work);return 0;}
    return 1;
}
/* ABI2 list field store: distinct compiler-only resolved provider import.
 * Never use ordinary obj_set or legacy ownership dispatch for kind-3.
 * The borrowed input may alias the old field; acquire before release. */
typedef struct OwnListFieldWrite {
    uint64_t version; /* exactly 2 */
    slot_t index, value;
} OwnListFieldWrite;
typedef char OwnListFieldWriteSize[(sizeof(OwnListFieldWrite)==24)?1:-1];
static slot_t own_list_field_write(slot_t raw, const OwnListFieldWrite *w) {
    OwnClass *c=(OwnClass *)(intptr_t)raw;
    if(!c||!w||w->version!=2||c->descriptor_version!=2||c->strong<=0||
       !c->view.slots||c->view.field_count<1||c->view.field_count>16||
       w->index<0||w->index>=c->view.field_count||
       ((c->fields>>(2*w->index))&3u)!=3u){
        OWN_FAIL("class ownership: invalid list field write");return 0;
    }
    slot_t *field=&c->view.slots[w->index];
    slot_t old=*field;
    if(old&&!own_collection_exact(old,OWN_COLLECTION_LIST))return 0;
    OwnCollection *value=own_collection_exact(w->value,OWN_COLLECTION_LIST);
    if(!value||!own_collection_retain(w->value))return 0;
    *field=w->value;
    OwnDropNode *work=0;own_collection_release_enqueue(old,OWN_COLLECTION_LIST,&work);own_drop_drain(work);
    return 1;
}
/* Distinct symbols are required in the exact versioned provider export
 * authority; a legacy signed provider cannot satisfy either import. */
slot_t wang_ownership_class_new_v2(slot_t nominal,slot_t encoded) {
    return own_class_new(nominal,encoded,2);
}
slot_t wang_ownership_list_field_v2(slot_t owner,slot_t descriptor) {
    return own_list_field_write(owner,(const OwnListFieldWrite *)(intptr_t)descriptor);
}
slot_t wang_ownership(int64_t op, slot_t a, slot_t b) {
    if(op==253){OWN_FAIL("class ownership: unknown legacy operation");return 0;}
    if(op==245)return own_collection_new(a);
    if(op==246)return own_collection_retain(a);
    if(op==247){own_collection_release(a);return 0;}
    if(op==248){OwnCollection*c=own_collection_exact(a,b);return c?c->view:0;}
    if(op==249){OwnCollection*c=own_collection_exact(a,OWN_COLLECTION_LIST);return c?own_collection_list_write(c,0,b,2):0;}
    if(op==250||op==251){OwnCollection*c=own_collection_exact(a,op==250?OWN_COLLECTION_LIST:OWN_COLLECTION_MAP);const OwnCollectionWrite*w=(const OwnCollectionWrite *)(intptr_t)b;
        if(!c||!w||w->version!=1){OWN_FAIL("class collection: invalid write descriptor");return 0;}
        return op==250?own_collection_list_write(c,w->key,w->value,w->mode):own_collection_map_write(c,w->key,w->value,w->mode);}
    if(op==252){OwnCollection*c=own_collection_exact(a,0);if(c)own_collection_clear(c);return 0;}

    if (op==236) return own_class_new(a,b,1);
    if (op==237) return own_class_retain((OwnClass *)(intptr_t)a)?a:0;
    if (op==238) { OwnDropNode *work=0;own_class_release_enqueue((OwnClass *)(intptr_t)a,&work);own_drop_drain(work);return 0; }
    if (op==239) return own_cell_new(a,1);
    if (op==220) return own_cell_new(a,0);
    if (op==222) { OwnDropNode *work=0;own_cell_release_enqueue((OwnCell *)(intptr_t)a,&work);own_drop_drain(work);return 0; }
    if (op==244) {
        if (!a) { OWN_FAIL("class ownership: empty wrapper"); return 0; }
        OwnCell *cell=(OwnCell *)(intptr_t)a;slot_t result=0;
        own_enter();
        if (cell->strong>0&&cell->class_payload&&own_class_retain_locked((OwnClass *)(intptr_t)cell->value)) result=cell->value;
        own_leave();if (!result) OWN_FAIL("class ownership: invalid wrapper projection");return result;
    }
    if (op == 228) {
        OwnFrame *frame = (OwnFrame *)t_alloc(sizeof(OwnFrame));
        if (!frame) { OWN_FAIL("arena: allocation failed"); return 0; }
        t_zero(frame, sizeof(*frame));
        frame->owners = 1;
        return (intptr_t)frame;
    }
    if (!a) {
        if (op == 227 || op == 232 || op == 235) OWN_FAIL("ownership: empty handle");
        return 0;
    }
    if (op < 228) {
        OwnCell *cell = (OwnCell *)(intptr_t)a;
        slot_t result = 0;
        own_enter();
        int bad=0;
        switch (op) {
            case 221: case 225: /* clone / weak upgrade */
                if (cell->strong>0) { if (cell->strong==INT64_MAX) bad=1; else { ++cell->strong; result=a; } }
                break;
            case 223: if (cell->weak==INT64_MAX) bad=1; else { ++cell->weak;result=a; } break;
            case 224: if (cell->weak<=0) bad=1; else --cell->weak; break;
            case 226: result=cell->strong; break;
            case 227: if (cell->class_payload) bad=1; else result=cell->value; break;
            default: bad=1; break;
        }
        int dead=!bad&&!cell->strong&&!cell->weak&&!cell->dropping;
        own_leave();
        if (bad) { OWN_FAIL("ownership: invalid control operation");return 0; }
        if (dead) t_free(cell);
        return result;
    }

    /* Frames do not cross threads. End frees all slots at once; outstanding
     * references retain only the dead frame descriptor, never freed data. */
    OwnRef *ref = (OwnRef *)(intptr_t)a;
    OwnFrame *frame = (op == 232 || op == 233) ? ref->frame : (OwnFrame *)(intptr_t)a;
    if (op == 229) {
        if (frame->ended) { OWN_FAIL("arena: frame has ended"); return 0; }
        if (frame->len == frame->cap) {
            int64_t cap = own_slots_next(frame->cap);
            if (!cap) { OWN_FAIL("arena: allocation failed"); return 0; }
            slot_t *slots = own_slots_new((uint64_t)cap * sizeof(slot_t));
            if (!slots) { OWN_FAIL("arena: allocation failed"); return 0; }
            /* References hold indices, not element addresses. */
            slot_t *old = frame->slots;
            if (old) t_copy(slots, old, (uint64_t)frame->len * sizeof(slot_t));
            frame->cap = cap;
            frame->slots = slots;
            if (old && !own_slots_release(old)) {
                OWN_FAIL("arena: slot release failed");
                return 0;
            }
        }
        ref = (OwnRef *)t_alloc(sizeof(OwnRef));
        if (!ref) { OWN_FAIL("arena: allocation failed"); return 0; }
        ref->frame = frame;
        ref->index = frame->len;
        frame->slots[frame->len++] = b;
        ++frame->refs;
        return (intptr_t)ref;
    }
    if (op == 230) return frame->len;
    if (op == 235) {
        /* Only a live lexical owner may be retained. End changes slot
         * access, not the lifetime of its still-owned descriptor. */
        const int64_t max_owners = (int64_t)(((uint64_t)-1) >> 1);
        if (frame->owners <= 0 || frame->owners == max_owners) {
            OWN_FAIL("arena: owner retain rejected");
            return 0;
        }
        ++frame->owners;
        return a;
    }
    if (op == 232) {
        if (frame->ended) { OWN_FAIL("arena: frame has ended"); return 0; }
        return frame->slots[ref->index];
    }
    if (op == 233) { --frame->refs; t_free(ref); }
    if (op == 234) --frame->owners;
    if (op == 231 || !frame->owners) {
        slot_t *slots = frame->slots;
        frame->ended = 1;
        frame->slots = 0;
        frame->len = frame->cap = 0;
        if (slots && !own_slots_release(slots)) OWN_FAIL("arena: slot release failed");
    }
    if (!frame->owners && !frame->refs) t_free(frame);
    return 0;
}
