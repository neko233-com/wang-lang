/* Release-time GNU provider variant. The C runtime is exact shared source;
 * CRT initializers run before this ordinary Win64 startup wrapper. */
#define mainCRTStartup wang_legacy_mainCRTStartup
#define main wang_user_slot_entry
#define __ImageBase wang_prelinked_unused_image_base
#define _fltused wang_prelinked_unused_fltused
#include "runtime.c"
#undef main
#undef mainCRTStartup
#undef __ImageBase
#undef _fltused
int main(int argc, char **argv) {
    (void)argc; (void)argv;
    fs_i32 code=wang_user_slot_entry(0,(char **)0);
    char gate[8];
    if(GetEnvironmentVariableA("WANG_AOT_MEMSTATS",gate,sizeof(gate))>0&&gate[0]=='1')fs_report_memstats();
    return code;
}
