/* macOS arm64 ordinary cooperating private-directory writer. Caller must
 * exclude hostile same-UID mutation; no protected-anchor or durability claim.
 * Called only under px_fs_guard. Strict Linux anonymous open remains separate. */
#include <sys/mount.h>
#define PX_MAC_CAP 32
#define PX_MAC_DEPTH 17
#define PX_MAC_FIRST 2305843009213693952LL
#define PX_MAC_LIMIT 4611686018427387904LL
#define PX_MAC_TOTAL (1LL<<40)
#define PX_MAC_WINDOW (1LL<<20)
typedef struct PXMacWriter{int64_t id,total,offset;int fd,depth,dirs[PX_MAC_DEPTH],cleanup;dev_t dev;ino_t ino;char path[PATH_MAX],stage[64];}PXMacWriter;
static PXMacWriter px_mac_slots[PX_MAC_CAP];static int64_t px_mac_next=PX_MAC_FIRST;
static PXMacWriter *px_mac_find(int64_t id){if(id<PX_MAC_FIRST||id>=PX_MAC_LIMIT)return 0;for(int i=0;i<PX_MAC_CAP;i++)if(px_mac_slots[i].id==id)return &px_mac_slots[i];return 0;}
static const char *px_mac_kind(int e){if(e==ENOENT)return "NotFound";if(e==EEXIST||e==EWOULDBLOCK)return "AlreadyExists";if(e==EACCES||e==EPERM)return "PermissionDenied";if(e==ELOOP||e==EXDEV)return "SandboxViolation";if(e==EINVAL||e==ENOTDIR||e==ENAMETOOLONG)return "InvalidPath";if(e==ENOTSUP||e==EOPNOTSUPP||e==ENOSYS)return "Unsupported";if(e==ESTALE)return "FileChanged";return "IoError";}
static int px_mac_acl(int fd){errno=0;acl_t acl=acl_get_fd_np(fd,ACL_TYPE_EXTENDED);if(acl){acl_free(acl);return EACCES;}return errno==ENOENT?0:errno?errno:EIO;}
static int px_mac_private(int fd,int final){struct stat st;if(fstat(fd,&st))return errno;if(!S_ISDIR(st.st_mode)||st.st_uid!=geteuid()||(st.st_mode&0700)!=0700||(st.st_mode&07022)||(final&&(st.st_mode&077)))return EACCES;return px_mac_acl(fd);}
static int px_mac_local(int fd){struct statfs s;if(fstatfs(fd,&s))return errno;return (s.f_flags&MNT_LOCAL)&&(!strcmp(s.f_fstypename,"apfs")||!strcmp(s.f_fstypename,"hfs"))?0:EOPNOTSUPP;}
static int px_mac_parent(PXMacWriter*w){return w->dirs[w->depth-1];}
static const char *px_mac_leaf(PXMacWriter*w){const char *p=strrchr(w->path,'/');return p?p+1:w->path;}
static int px_mac_exact(PXMacWriter*w,const char*name){struct stat s;if(w->fd<0||w->depth<1)return EBADF;if(fstatat(px_mac_parent(w),name,&s,AT_SYMLINK_NOFOLLOW))return errno;return s.st_dev==w->dev&&s.st_ino==w->ino?0:ESTALE;}
static int px_mac_cleanup(PXMacWriter*w){if(!w->cleanup)return EBADF;w->cleanup=0;int e=px_mac_exact(w,w->stage);if(e)return e;return unlinkat(px_mac_parent(w),w->stage,0)?errno:0;}
static void px_mac_drop(PXMacWriter*w){if(w->cleanup)(void)px_mac_cleanup(w);if(w->fd>=0)close(w->fd);for(int i=0;i<w->depth;i++)close(w->dirs[i]);w->fd=-1;w->depth=0;w->id=0;}
static void px_writer_clear(void){for(int i=0;i<PX_MAC_CAP;i++)if(px_mac_slots[i].id)px_mac_drop(&px_mac_slots[i]);}
static int px_mac_same(int a,int b){struct stat x,y;if(fstat(a,&x)||fstat(b,&y))return errno;return x.st_dev==y.st_dev&&x.st_ino==y.st_ino?0:ELOOP;}
static int px_mac_dir(int parent,const char*name,int*out){int fd=openat(parent,name,px_dir_flags);if(fd<0)return errno;*out=fd;return 0;}
static int px_mac_root(int*out){int fd=-1,e=px_mac_dir(AT_FDCWD,"/",&fd);if(e)return e;const char*p=px_root;if(*p!='/'){close(fd);return EINVAL;}p++;while(*p){const char*s=strchr(p,'/');size_t n=s?(size_t)(s-p):strlen(p);if(!n||n>NAME_MAX){close(fd);return EINVAL;}char part[NAME_MAX+1];memcpy(part,p,n);part[n]=0;int next=-1;e=px_mac_dir(fd,part,&next);close(fd);if(e)return e;fd=next;p=s?s+1:p+n;}*out=fd;return 0;}
static int px_mac_path(const char*p){if(!p||!*p||strlen(p)>=PATH_MAX)return EINVAL;const char*s=p;int count=0;while(*s){const char*slash=strchr(s,'/');size_t n=slash?(size_t)(slash-s):strlen(s);if(!n||n>NAME_MAX||++count>PX_MAC_DEPTH|| (n==1&&s[0]=='.')||(n==2&&s[0]=='.'&&s[1]=='.'))return EINVAL;for(size_t i=0;i<n;i++)if((unsigned char)s[i]<32||(unsigned char)s[i]==127||s[i]=='\\')return EINVAL;if(!slash)return !strncmp(s,".wang-stage-",12)?EINVAL:0;s=slash+1;}return EINVAL;}
static int px_mac_walk(PXMacWriter*w,const char*path){int e=px_mac_path(path);if(e)return e;e=px_mac_root(&w->dirs[0]);if(e)return e;w->depth=1;e=px_mac_same(w->dirs[0],px_rootfd);if(e)return e;const char*p=path,*slash;while((slash=strchr(p,'/'))){char part[NAME_MAX+1];size_t n=(size_t)(slash-p);memcpy(part,p,n);part[n]=0;int parent=px_mac_parent(w);e=px_mac_private(parent,0);if(e)return e;int fd=-1;e=px_mac_dir(parent,part,&fd);if(e)return e;w->dirs[w->depth++]=fd;struct stat a,b;if(fstat(parent,&a)||fstat(fd,&b))return errno;if(a.st_dev!=b.st_dev)return EXDEV;p=slash+1;}e=px_mac_private(px_mac_parent(w),1);return e?e:px_mac_local(px_mac_parent(w));}
static int px_mac_revalidate(PXMacWriter*w){PXMacWriter now={0};now.fd=-1;int e=px_mac_walk(&now,w->path);if(!e&&now.depth!=w->depth)e=ELOOP;for(int i=0;!e&&i<w->depth;i++){e=px_mac_private(w->dirs[i],i+1==w->depth);if(!e)e=px_mac_same(w->dirs[i],now.dirs[i]);}px_mac_drop(&now);return e;}
static int px_mac_absent(PXMacWriter*w){struct stat s;if(!fstatat(px_mac_parent(w),px_mac_leaf(w),&s,AT_SYMLINK_NOFOLLOW))return EEXIST;return errno==ENOENT?0:errno;}
static int px_mac_file(PXMacWriter*w,int64_t size){struct stat s;if(fstat(w->fd,&s))return errno;if(!S_ISREG(s.st_mode)||s.st_uid!=geteuid()||(s.st_mode&07777)!=0600||s.st_nlink!=1||s.st_size!=size||s.st_dev!=w->dev||s.st_ino!=w->ino)return ESTALE;return px_mac_acl(w->fd);}
static slot_t px_writer_open(slot_t input,int64_t total){(void)input;(void)total;return t_fs_range_error("Unsupported");}
static slot_t px_writer_open_cooperating(slot_t input,int64_t total){
 int e=px_init();if(e)return t_fs_range_error(px_mac_kind(e));if(!(px_caps&PX_WRITE)||!(px_caps&PX_WALK))return t_fs_range_error("PermissionDenied");if(total<0||total>PX_MAC_TOTAL)return t_fs_range_error("InvalidRange");
 PXMacWriter*w=0;for(int i=0;i<PX_MAC_CAP;i++)if(!px_mac_slots[i].id){w=&px_mac_slots[i];break;}if(!w||px_mac_next>=PX_MAC_LIMIT)return t_fs_range_error("CapacityExceeded");
 const char*path=px_text(input);e=px_mac_path(path);if(e)return t_fs_range_error(px_mac_kind(e));memset(w,0,sizeof(*w));w->fd=-1;strcpy(w->path,path);w->total=total;
 e=px_mac_walk(w,path);if(!e&&flock(px_mac_parent(w),LOCK_EX|LOCK_NB))e=errno;if(!e)e=px_mac_absent(w);
 unsigned char random[16];if(!e&&!t_entropy_provider(random,sizeof random))e=EIO;if(!e){strcpy(w->stage,".wang-stage-");t_to_hex(random,sizeof random,w->stage+12);w->fd=openat(px_mac_parent(w),w->stage,O_CREAT|O_EXCL|O_NOFOLLOW|O_CLOEXEC|O_RDWR,0600);if(w->fd<0)e=errno;}
 if(!e){struct stat s;if(fstat(w->fd,&s))e=errno;else{w->dev=s.st_dev;w->ino=s.st_ino;w->cleanup=1;}}
 if(!e)e=px_mac_file(w,0);if(!e)e=px_mac_exact(w,w->stage);if(!e)e=px_mac_revalidate(w);if(e){px_mac_drop(w);return t_fs_range_error(px_mac_kind(e));}
 w->id=px_mac_next++;return wang_result_new(0,(slot_t)w->id);
}
static slot_t px_writer_append(int64_t id,int64_t offset,slot_t bytes){
 PXMacWriter*w=px_mac_find(id);if(!w)return t_fs_range_error("InvalidHandle");if(!(px_caps&PX_WRITE)||!(px_caps&PX_WALK)){px_mac_drop(w);return t_fs_range_error("PermissionDenied");}
 TWangStr*data=(TWangStr*)(intptr_t)bytes;if(!data||!data->data||!data->len||data->len>PX_MAC_WINDOW||offset!=w->offset||offset<0||offset>w->total||(uint64_t)(w->total-offset)<data->len){px_mac_drop(w);return t_fs_range_error("InvalidRange");}
 int e=px_mac_revalidate(w);if(!e)e=px_mac_file(w,offset);if(!e)e=px_mac_exact(w,w->stage);if(!e)e=px_write_all(w->fd,data->data,data->len);int64_t end=offset+(int64_t)data->len;if(!e)e=px_mac_file(w,end);if(!e)e=px_mac_exact(w,w->stage);if(e){px_mac_drop(w);return t_fs_range_error(px_mac_kind(e));}w->offset=end;return wang_result_new(0,(slot_t)end);
}
static slot_t px_mac_receipt(int committed,int known,int stable,int64_t accepted,const char*warning){slot_t m=wang_map_new();wang_json_set(m,px_string("committed"),t_json_bool(committed));wang_json_set(m,px_string("visibilityKnown"),t_json_bool(known));wang_json_set(m,px_string("pathStable"),t_json_bool(stable));wang_json_set(m,px_string("durable"),t_json_bool(0));char n[32];snprintf(n,sizeof n,"%lld",(long long)accepted);wang_json_set(m,px_string("acceptedBytes"),px_string(n));wang_json_set(m,px_string("warning"),px_string(warning));return t_sys_ok(m);}
static slot_t px_writer_commit(int64_t id){
 PXMacWriter*w=px_mac_find(id);if(!w)return t_sys_err("InvalidHandle","","");if(!(px_caps&PX_WRITE)||!(px_caps&PX_WALK)){px_mac_drop(w);return t_sys_err("PermissionDenied","","");}if(w->offset!=w->total){px_mac_drop(w);return t_sys_err("InvalidRange","","");}
 int e=px_mac_revalidate(w);if(!e)e=px_mac_file(w,w->total);if(!e)e=px_mac_exact(w,w->stage);if(!e)e=px_mac_absent(w);if(!e&&fsync(w->fd))e=errno;if(!e)e=px_mac_revalidate(w);if(!e)e=px_mac_file(w,w->total);if(!e)e=px_mac_exact(w,w->stage);
 if(e){px_mac_drop(w);return t_sys_err(px_mac_kind(e),"","");}
 w->cleanup=0;int fd=px_mac_parent(w);int64_t accepted=w->total;
 if(renameatx_np(fd,w->stage,fd,px_mac_leaf(w),RENAME_EXCL)){e=errno;if(e==EEXIST){w->cleanup=1;px_mac_drop(w);return t_sys_err("AlreadyExists","","");}px_mac_drop(w);return px_mac_receipt(0,0,0,accepted,"PublicationUnknown");}
 int stable=!px_mac_revalidate(w)&&!px_mac_file(w,w->total)&&!px_mac_exact(w,px_mac_leaf(w));(void)fsync(fd);px_mac_drop(w);return px_mac_receipt(1,1,stable,accepted,stable?"DurabilityUnconfirmed":"PathAndDurabilityUnconfirmed");
}
static slot_t px_writer_abort(int64_t id){PXMacWriter*w=px_mac_find(id);if(!w)return t_fs_range_error("InvalidHandle");int e=px_mac_cleanup(w);px_mac_drop(w);return e?t_fs_range_error(px_mac_kind(e)):wang_result_new(0,(slot_t)1);}
