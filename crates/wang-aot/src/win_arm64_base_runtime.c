/* Maintainer ARM64 base prelinked profile only. The target GNU CRT runs
 * before this wrapper; do not compile ordinary Wang programs with a C
 * toolchain. The same freestanding runtime is part of the frozen asset. */
#if !defined(_WIN32) || !(defined(__aarch64__) || defined(_M_ARM64)) || !defined(WANG_FREESTANDING)
#error Windows ARM64 freestanding base profile only
#endif
_Static_assert(sizeof(void*)==8&&sizeof(long)==4,"Windows ARM64 LLP64 required");
#define mainCRTStartup wang_arm64_legacy_mainCRTStartup
#define main wang_user_slot_entry
#define __ImageBase wang_arm64_prelinked_unused_image_base
#define _fltused wang_arm64_prelinked_unused_fltused
#include "runtime.c"
#undef main
#undef mainCRTStartup
#undef __ImageBase
#undef _fltused
int main(int argc,char **argv){
    (void)argc;(void)argv;
    /* Existing real Windows Os.Args reads GetCommandLineW independently. */
    fs_i32 code=wang_user_slot_entry(0,(char **)0);
    char gate[8];if(GetEnvironmentVariableA("WANG_AOT_MEMSTATS",gate,sizeof(gate))>0&&gate[0]=='1')fs_report_memstats();
    return code;
}
