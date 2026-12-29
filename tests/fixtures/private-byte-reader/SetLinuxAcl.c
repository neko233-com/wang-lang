// Disposable Linux x64 fixture only: a named uid ACL with mask zero keeps
// group mode bits zero, but ACL presence must still be rejected.
#define _GNU_SOURCE
#include <assert.h>
#include <stdint.h>
#include <fcntl.h>
#include <unistd.h>
#include <sys/xattr.h>
#include <sys/stat.h>
#include <stdio.h>
struct Entry {uint16_t tag,perm;uint32_t id;};
struct Acl {uint32_t version;struct Entry entries[5];};
int main(int argc,char **argv){
    assert(argc==2);int fd=open(argv[1],O_RDONLY|O_CLOEXEC|O_NOFOLLOW);assert(fd>=0);
    const struct Acl acl={2,{{1,6,UINT32_MAX},{2,4,65534},{4,0,UINT32_MAX},{16,0,UINT32_MAX},{32,0,UINT32_MAX}}};
    assert(fsetxattr(fd,"system.posix_acl_access",&acl,sizeof(acl),0)==0);
    struct stat st;assert(fstat(fd,&st)==0&&(st.st_mode&077)==0);
    assert(fgetxattr(fd,"system.posix_acl_access",NULL,0)>0);close(fd);
    puts("synthetic Linux access ACL present despite mode0600");
    return 0;
}
