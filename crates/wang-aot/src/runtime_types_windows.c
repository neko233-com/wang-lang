/* Win64-only Types lane: preserve identical Linux and Apple runtime sources. */
#include "runtime_types.c"
#include "msi_authoring_windows.inc"
int64_t wang_msi_authoring_database(int64_t request,int64_t scratch){
#if defined(_WIN64) && defined(WANG_FREESTANDING)
 AcquireSRWLockExclusive(&t_byte_reader_guard);slot_t result=wmsi_authoring_windows((const TWangStr *)(intptr_t)request,(const TWangStr *)(intptr_t)scratch);ReleaseSRWLockExclusive(&t_byte_reader_guard);return result;
#else
 (void)request;(void)scratch;return wang_result_new(1,(slot_t)(intptr_t)t_wstr_new("Unsupported",11));
#endif
}
