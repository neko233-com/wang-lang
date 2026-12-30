/* Isolated static-PIE startup qualification. The genuine musl rcrt1 has
 * applied RELATIVE relocations. Seal the validated PT_GNU_RELRO before
 * calling the genuine libc startup (which initializes TLS and constructors).
 * No libc calls, TLS, stack guard, global data or alternate relocation code. */
#include <elf.h>
#include <stdint.h>
#include <stddef.h>
typedef int (*main_fn)(int,char **,char **);
typedef void (*init_fn)(void);
extern int __real___libc_start_main(main_fn,int,char**,init_fn,init_fn,init_fn);
static __attribute__((noreturn)) void refuse(void){long r;__asm__ volatile("syscall":"=a"(r):"a"(231L),"D"(120L):"rcx","r11","memory");(void)r;__builtin_trap();}
static long protect(uintptr_t address,uintptr_t size){long r;__asm__ volatile("syscall":"=a"(r):"a"(10L),"D"(address),"S"(size),"d"(1L):"rcx","r11","memory");return r;}
static uintptr_t checked_add(uintptr_t a,uintptr_t b){if(a>UINTPTR_MAX-b)refuse();return a+b;}
static uintptr_t page_start(uintptr_t v){return v&~(uintptr_t)4095;}
static uintptr_t page_end(uintptr_t v){return page_start(checked_add(v,4095));}
static int contains(uintptr_t lo,uintptr_t hi,uintptr_t a,uintptr_t z){return lo<=a&&a<z&&z<=hi;}
int __wrap___libc_start_main(main_fn main,int argc,char **argv,init_fn init,init_fn fini,init_fn ldso_fini){
    if(argc<0||argc>1048576||!argv||argv[argc])refuse();
    char **env=argv+(size_t)argc+1;size_t envc=0;while(env[envc])if(++envc>65536)refuse();
    const Elf64_auxv_t *aux=(const Elf64_auxv_t*)(env+envc+1);
    uintptr_t table=0,n=0,ent=0,page=0;unsigned seen=0;size_t i;
    for(i=0;i<128;i++){uintptr_t tag=aux[i].a_type,v=aux[i].a_un.a_val;unsigned mask=0;if(tag==AT_NULL)break;switch(tag){case AT_PHDR:mask=1;table=v;break;case AT_PHNUM:mask=2;n=v;break;case AT_PHENT:mask=4;ent=v;break;case AT_PAGESZ:mask=8;page=v;break;default:break;}if(mask&&(seen&mask))refuse();seen|=mask;}
    if(i==128||seen!=15||!table||n<1||n>64||ent!=sizeof(Elf64_Phdr)||page!=4096)refuse();
    const Elf64_Phdr *ph=(const Elf64_Phdr*)table;uintptr_t base=0;unsigned phdrs=0,relros=0,dynamics=0,stacks=0;
    uintptr_t rlo=0,rhi=0,plo=0,phi=0,dlo=0,dhi=0;
    for(i=0;i<n;i++){const Elf64_Phdr *p=&ph[i];if(p->p_type==PT_INTERP)refuse();if(p->p_type==PT_PHDR){if(++phdrs!=1||table<p->p_vaddr||p->p_memsz<n*sizeof *ph)refuse();base=table-p->p_vaddr;}}
    if(phdrs!=1||!base||base%4096)refuse();
    unsigned table_owner=0,relro_owner=0,got_owner=0;uintptr_t glo=0,ghi=0;uintptr_t table_end=checked_add(table,n*sizeof *ph);
    for(i=0;i<n;i++){
        const Elf64_Phdr*p=&ph[i];uintptr_t a=checked_add(base,p->p_vaddr),z=checked_add(a,p->p_memsz);
        if(p->p_type==PT_GNU_STACK){if(++stacks!=1||(p->p_flags&PF_X))refuse();}
        if(p->p_type==PT_DYNAMIC){if(++dynamics!=1||p->p_memsz==0)refuse();dlo=a;dhi=z;}
        if(p->p_type==PT_GNU_RELRO){if(++relros!=1||p->p_memsz==0||p->p_flags!=PF_R)refuse();rlo=a;rhi=z;plo=page_start(a);phi=page_end(z);if(phi-plo>64u*1024u*1024u)refuse();}
        if(p->p_type!=PT_LOAD)continue;
        if(!p->p_memsz||p->p_filesz>p->p_memsz||p->p_memsz>512u*1024u*1024u||p->p_align!=4096||(p->p_vaddr&4095)!=(p->p_offset&4095)||(p->p_flags&(PF_W|PF_X))==(PF_W|PF_X)||!(p->p_flags&PF_R))refuse();
        if(p->p_vaddr==0x1000000u){if(++got_owner!=1||p->p_flags!=(PF_R|PF_W)||p->p_filesz!=0||a%4096||z%4096||p->p_memsz>16u*1024u*1024u)refuse();glo=a;ghi=z;}
        uintptr_t lo=page_start(a),hi=page_end(z);for(size_t j=0;j<i;j++){const Elf64_Phdr*q=&ph[j];if(q->p_type!=PT_LOAD)continue;uintptr_t qa=checked_add(base,q->p_vaddr),qz=checked_add(qa,q->p_memsz);if(lo<page_end(qz)&&page_start(qa)<hi)refuse();}
        if(contains(a,checked_add(a,p->p_filesz),table,table_end)&&p->p_flags==PF_R)table_owner++;
    }
    if(relros!=1||dynamics!=1||stacks!=1||table_owner!=1||!contains(rlo,rhi,dlo,dhi))refuse();
    for(i=0;i<n;i++){const Elf64_Phdr*p=&ph[i];if(p->p_type!=PT_LOAD)continue;uintptr_t a=checked_add(base,p->p_vaddr),z=checked_add(a,p->p_memsz);if(contains(a,z,rlo,rhi)&&contains(page_start(a),page_end(z),plo,phi)&&p->p_flags==(PF_R|PF_W))relro_owner++;}
    if(relro_owner!=1||got_owner!=1||protect(plo,phi-plo)!=0||protect(glo,ghi-glo)!=0)refuse();
    return __real___libc_start_main(main,argc,argv,init,fini,ldso_fini);
}
