/* Exact private provider failure seam, compiled only for this harness.
 * Include real runtime type implementation so no public failure hook exists. */
#include "runtime_types.c"
static int calls=0;
static int partial_failure(unsigned char *bytes,t_u64 count){
    ++calls;
    if(count>0) bytes[0]=0x5a;
    return 0;
}
static int deterministic_probe(unsigned char *bytes,t_u64 count){
    ++calls;
    for(t_u64 i=0;i<count;++i)bytes[i]=0xa5;
    return 1;
}
static int exact_error(int64_t result,const char *label){
    if(wang_result_tag(result)!=1)return 0;
    TWangStr *payload=(TWangStr *)(intptr_t)wang_result_payload(result);
    int ok=payload&&payload->len==(t_u64)t_strlen_(label)&&memcmp(payload->data,label,(size_t)payload->len)==0;
    wang_result_release(result,1);
    return ok;
}
int main(void){
    if(!exact_error(t_secure_random_with(0,partial_failure),"InvalidLength")||calls!=0)return 1;
    if(!exact_error(t_secure_random_with(65537,partial_failure),"InvalidLength")||calls!=0)return 2;
    if(!exact_error(t_secure_random_with(32,partial_failure),"EntropyUnavailable")||calls!=1)return 3;
    int64_t result=t_secure_random_with(32,deterministic_probe);
    if(wang_result_tag(result)!=0||calls!=2)return 4;
    TWangStr *payload=(TWangStr *)(intptr_t)wang_result_payload(result);
    if(!payload||payload->len!=32||payload->owner!=payload)return 5;
    for(int i=0;i<32;++i)if((unsigned char)payload->data[i]!=0xa5)return 6;
    wang_result_release(result,0);
    result=wang_crypto_secure_random_bytes(32);
    if(wang_result_tag(result)!=0)return 7;
    payload=(TWangStr *)(intptr_t)wang_result_payload(result);
    if(!payload||payload->len!=32||payload->owner!=payload)return 8;
    wang_result_release(result,0);
    puts("secure random private native provider failure/length/ownership PASS");
    return 0;
}
