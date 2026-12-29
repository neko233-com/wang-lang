/* Linux local anonymous held writer. Called under px_fs_guard. All other
 * hosted targets explicitly Unsupported. No path-based publish fallback. */
#if defined(__linux__) && defined(__x86_64__)
#include <sys/vfs.h>
#define PX_WRITER_CAP 32
#define PX_WRITER_DEPTH 17
#define PX_WRITER_WINDOW 1048576
#define PX_WRITER_FIRST 2305843009213693952LL
#define PX_WRITER_LIMIT 4611686018427387904LL
typedef struct PXWriter {int64_t id,total,offset;int fd,depth,dirs[PX_WRITER_DEPTH];char path[PATH_MAX];} PXWriter;
static PXWriter px_writers[PX_WRITER_CAP];
static int64_t px_writer_next=PX_WRITER_FIRST;
static PXWriter *px_writer_find(int64_t id){if(id<PX_WRITER_FIRST||id>=PX_WRITER_LIMIT)return 0;for(int i=0;i<PX_WRITER_CAP;i++)if(px_writers[i].id==id)return &px_writers[i];return 0;}
static const char *px_writer_kind(int e){
    if(e==ENOENT)return "NotFound";if(e==EEXIST)return "AlreadyExists";if(e==EACCES||e==EPERM)return "PermissionDenied";
    if(e==ELOOP||e==EXDEV)return "SandboxViolation";if(e==EINVAL||e==ENOTDIR||e==ENAMETOOLONG)return "InvalidPath";
    if(e==EOPNOTSUPP||e==ENOSYS)return "Unsupported";if(e==ESTALE)return "FileChanged";return "IoError";
}
static void px_writer_drop(PXWriter *w){
    if(w->fd>=0)close(w->fd);for(int i=0;i<w->depth;i++)close(w->dirs[i]);w->fd=-1;w->depth=0;w->id=0;
}
static void px_writer_clear(void){for(int i=0;i<PX_WRITER_CAP;i++)if(px_writers[i].id)px_writer_drop(&px_writers[i]);}
static int px_writer_dir_at(int parent,const char *name,int *out){
    int fd=openat(parent,name,px_dir_flags);if(fd<0){int err=errno;struct stat st;if(!fstatat(parent,name,&st,AT_SYMLINK_NOFOLLOW)&&S_ISLNK(st.st_mode))err=ELOOP;return err;}*out=fd;return 0;
}
static int px_writer_root(int *out){
    int fd=-1,e=px_writer_dir_at(AT_FDCWD,"/",&fd);if(e)return e;
    const char *p=px_root;if(*p!='/'){close(fd);return EINVAL;}p++;
    while(*p){const char *slash=strchr(p,'/');size_t n=slash?(size_t)(slash-p):strlen(p);if(!n||n>NAME_MAX){close(fd);return EINVAL;}char part[NAME_MAX+1];memcpy(part,p,n);part[n]=0;int next=-1;e=px_writer_dir_at(fd,part,&next);close(fd);if(e)return e;fd=next;p=slash?slash+1:p+n;}
    *out=fd;return 0;
}
static int px_writer_path(const char *path){
    if(!path||!*path||strlen(path)>=PATH_MAX)return EINVAL;
    int count=0;const char *p=path;
    for(;;){const char *slash=strchr(p,'/');size_t n=slash?(size_t)(slash-p):strlen(p);if(!n||n>NAME_MAX||++count>PX_WRITER_DEPTH||(n==1&&p[0]=='.')||(n==2&&p[0]=='.'&&p[1]=='.'))return EINVAL;for(size_t i=0;i<n;i++){unsigned char c=(unsigned char)p[i];if(c<32||c==127||c=='\\')return EINVAL;}if(!slash)break;p=slash+1;}
    return 0;
}
static int px_writer_no_acl(int fd,const char *name){
    ssize_t n=fgetxattr(fd,name,0,0);if(n>=0)return EACCES;return errno==ENODATA?0:errno;
}
static int px_writer_private_dir(int fd,int final){
    struct stat st;if(fstat(fd,&st))return errno;if(!S_ISDIR(st.st_mode)||st.st_uid!=geteuid()||(st.st_mode&0700)!=0700||(st.st_mode&07022)||(final&&(st.st_mode&077)))return EACCES;
    int e=px_writer_no_acl(fd,"system.posix_acl_access");if(e)return e;return px_writer_no_acl(fd,"system.posix_acl_default");
}
static int px_writer_same(int a,int b,int *same){
    struct stat x,y;if(fstat(a,&x)||fstat(b,&y))return errno;*same=x.st_dev==y.st_dev&&x.st_ino==y.st_ino;return 0;
}
static int px_writer_supported(int fd){
    struct statfs st;if(fstatfs(fd,&st))return errno;
    unsigned long kind=(unsigned long)st.f_type;return kind==0x01021994UL||kind==0xef53UL||kind==0x58465342UL||kind==0x9123683eUL?0:EOPNOTSUPP;
}
static int px_writer_walk(PXWriter *w,const char *path){
    int e=px_writer_path(path);if(e)return e;
    e=px_writer_root(&w->dirs[0]);if(e)return e;w->depth=1;
    int same=0;e=px_writer_same(w->dirs[0],px_rootfd,&same);if(e||!same)return e?e:ELOOP;
    const char *p=path,*slash;
    while((slash=strchr(p,'/'))){
        char part[NAME_MAX+1];size_t n=(size_t)(slash-p);memcpy(part,p,n);part[n]=0;
        int parent=w->dirs[w->depth-1];e=px_writer_private_dir(parent,0);if(e)return e;
        int fd=-1;e=px_writer_dir_at(parent,part,&fd);if(e)return e;w->dirs[w->depth++]=fd;
        struct stat a,b;if(fstat(parent,&a)||fstat(fd,&b))return errno;if(a.st_dev!=b.st_dev)return EXDEV;
        p=slash+1;
    }
    e=px_writer_private_dir(w->dirs[w->depth-1],1);if(e)return e;return px_writer_supported(w->dirs[w->depth-1]);
}
static int px_writer_parent(PXWriter *w){return w->dirs[w->depth-1];}
static const char *px_writer_leaf(PXWriter *w){const char *p=strrchr(w->path,'/');return p?p+1:w->path;}
static int px_writer_absent(PXWriter *w){
    struct stat st;if(!fstatat(px_writer_parent(w),px_writer_leaf(w),&st,AT_SYMLINK_NOFOLLOW))return EEXIST;return errno==ENOENT?0:errno;
}
static int px_writer_file_ok(PXWriter *w,int64_t expected){
    struct stat st;if(fstat(w->fd,&st))return errno;
    if(!S_ISREG(st.st_mode)||st.st_uid!=geteuid()||(st.st_mode&07777)!=0600||st.st_nlink!=0||st.st_size!=expected)return ESTALE;
    return px_writer_no_acl(w->fd,"system.posix_acl_access");
}
static int px_writer_revalidate(PXWriter *w){
    PXWriter current={0};current.fd=-1;int e=px_writer_walk(&current,w->path);
    if(!e&&current.depth!=w->depth)e=ELOOP;
    for(int i=0;!e&&i<w->depth;i++){int same=0;e=px_writer_private_dir(w->dirs[i],i+1==w->depth);if(!e)e=px_writer_same(w->dirs[i],current.dirs[i],&same);if(!e&&!same)e=ELOOP;}
    px_writer_drop(&current);return e;
}
static slot_t px_writer_open(slot_t input,int64_t total){
    int e=px_init();if(e)return t_fs_range_error(px_writer_kind(e));
    if(!(px_caps&PX_WRITE)||!(px_caps&PX_WALK))return t_fs_range_error("PermissionDenied");
    if(total<0)return t_fs_range_error("InvalidRange");
    PXWriter *w=0;for(int i=0;i<PX_WRITER_CAP;i++)if(!px_writers[i].id){w=&px_writers[i];break;}if(!w||px_writer_next>=PX_WRITER_LIMIT)return t_fs_range_error("CapacityExceeded");
    const char *path=px_text(input);e=px_writer_path(path);if(e)return t_fs_range_error(px_writer_kind(e));
    memset(w,0,sizeof(*w));w->fd=-1;strcpy(w->path,path);w->total=total;
    e=px_writer_walk(w,path);if(!e)e=px_writer_absent(w);
    if(!e){w->fd=openat(px_writer_parent(w),".",O_TMPFILE|O_RDWR|O_CLOEXEC,0600);if(w->fd<0){e=errno;if(e==EINVAL||e==EISDIR)e=EOPNOTSUPP;}}
    if(!e&&fchmod(w->fd,0600))e=errno;if(!e)e=px_writer_file_ok(w,0);if(!e)e=px_writer_revalidate(w);
    if(e){px_writer_drop(w);return t_fs_range_error(px_writer_kind(e));}
    w->id=px_writer_next++;return wang_result_new(0,(slot_t)w->id);
}
static slot_t px_writer_append(int64_t id,int64_t offset,slot_t bytes){
    PXWriter *w=px_writer_find(id);if(!w)return t_fs_range_error("InvalidHandle");
    if(!(px_caps&PX_WRITE)||!(px_caps&PX_WALK)){px_writer_drop(w);return t_fs_range_error("PermissionDenied");}
    TWangStr *data=(TWangStr*)(intptr_t)bytes;
    if(!data||!data->data||!data->len||data->len>PX_WRITER_WINDOW||offset!=w->offset||offset<0||offset>w->total||(uint64_t)(w->total-offset)<(uint64_t)data->len){px_writer_drop(w);return t_fs_range_error("InvalidRange");}
    int e=px_writer_revalidate(w);if(!e)e=px_writer_file_ok(w,offset);
    if(!e)e=px_write_all(w->fd,data->data,data->len);
    int64_t end=offset+(int64_t)data->len;if(!e)e=px_writer_file_ok(w,end);
    if(e){px_writer_drop(w);return t_fs_range_error(px_writer_kind(e));}
    w->offset=end;return wang_result_new(0,(slot_t)end);
}
static slot_t px_writer_receipt(int committed,int known,int stable,int durable,int64_t accepted,const char *warning){
    slot_t m=wang_map_new();
    wang_json_set(m,px_string("committed"),t_json_bool(committed));wang_json_set(m,px_string("visibilityKnown"),t_json_bool(known));
    wang_json_set(m,px_string("pathStable"),t_json_bool(stable));wang_json_set(m,px_string("durable"),t_json_bool(durable));
    /* JSON decimal string avoids narrowing/precision loss at 64-bit boundary. */
    char n[32];snprintf(n,sizeof(n),"%lld",(long long)accepted);wang_json_set(m,px_string("acceptedBytes"),px_string(n));wang_json_set(m,px_string("warning"),px_string(warning));return t_sys_ok(m);
}
static slot_t px_writer_commit(int64_t id){
    PXWriter *w=px_writer_find(id);if(!w)return t_sys_err("InvalidHandle","","");
    if(!(px_caps&PX_WRITE)||!(px_caps&PX_WALK)){px_writer_drop(w);return t_sys_err("PermissionDenied","","");}
    if(w->offset!=w->total){px_writer_drop(w);return t_sys_err("InvalidRange","","");}
    int e=px_writer_file_ok(w,w->total);if(!e&&fsync(w->fd))e=errno;
    if(!e)e=px_writer_revalidate(w);if(!e)e=px_writer_file_ok(w,w->total);if(!e)e=px_writer_absent(w);
    if(e){px_writer_drop(w);return t_sys_err(px_writer_kind(e),"","");}
    if(linkat(w->fd,"",px_writer_parent(w),px_writer_leaf(w),AT_EMPTY_PATH)){
        e=errno;px_writer_drop(w);
        if(e==EEXIST||e==EACCES||e==EPERM||e==EOPNOTSUPP||e==EINVAL||e==ENOSYS||e==ENOENT)return t_sys_err(px_writer_kind(e==EINVAL?EOPNOTSUPP:e),"","");
        return px_writer_receipt(0,0,0,0,0,"PublicationUnknown");
    }
    struct statfs storage;int durable=fsync(px_writer_parent(w))==0&&!fstatfs(px_writer_parent(w),&storage)&&(unsigned long)storage.f_type!=0x01021994UL;int stable=0;struct stat held,leaf;
    if(!px_writer_revalidate(w)&&!fstat(w->fd,&held)&&!fstatat(px_writer_parent(w),px_writer_leaf(w),&leaf,AT_SYMLINK_NOFOLLOW)&&held.st_dev==leaf.st_dev&&held.st_ino==leaf.st_ino&&held.st_size==w->total)stable=1;
    int64_t accepted=w->total;px_writer_drop(w);
    return px_writer_receipt(1,1,stable,durable,accepted,stable?(durable?"":"DurabilityUnconfirmed"):(durable?"PathUnconfirmed":"PathAndDurabilityUnconfirmed"));
}
static slot_t px_writer_abort(int64_t id){PXWriter *w=px_writer_find(id);if(!w)return t_fs_range_error("InvalidHandle");px_writer_drop(w);return wang_result_new(0,(slot_t)1);}
#elif defined(__APPLE__) && defined(__aarch64__)
#include "mac_cooperating_writer.inc"
#else
static void px_writer_clear(void){}
static slot_t px_writer_open(slot_t input,int64_t total){(void)input;(void)total;return t_fs_range_error("Unsupported");}
static slot_t px_writer_append(int64_t id,int64_t offset,slot_t data){(void)id;(void)offset;(void)data;return t_fs_range_error("Unsupported");}
static slot_t px_writer_commit(int64_t id){(void)id;return t_sys_err("Unsupported","","");}
static slot_t px_writer_abort(int64_t id){(void)id;return t_fs_range_error("Unsupported");}
#endif
