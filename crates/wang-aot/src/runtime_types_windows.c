/* Win64-only Types lane: preserve identical Linux and Apple runtime sources. */
#include "runtime_types.c"
#include "msi_authoring_windows.inc"
/* The caller cannot supply a filename or foreign handle. This adapter is
 * selected only by an explicit private-session read in a stock Win64 app. */
extern int wg_read_private_session(const char *, t_u64, unsigned char *);
int64_t wang_win_private_session_token(void) {
    AcquireSRWLockExclusive(&t_byte_reader_guard);
    const char *root = t_sys_root_ptr();
    TWangStr *bytes = 0;
    if (root && t_sys_cap_read && t_sys_cap_traverse) {
        bytes = t_wstr_new(0,64);
        if (bytes && !wg_read_private_session(root,t_sys_len(root),(unsigned char *)bytes->data)) {
            t_drop_owned_string(bytes);
            bytes = 0;
        }
    }
    ReleaseSRWLockExclusive(&t_byte_reader_guard);
    if (!bytes) return t_fs_range_error("PermissionDenied");
    bytes->owner=bytes;
    return wang_result_new(0,(slot_t)(intptr_t)bytes);
}
int64_t wang_msi_authoring_database(int64_t request,int64_t scratch){
#if defined(_WIN64) && defined(WANG_FREESTANDING)
 AcquireSRWLockExclusive(&t_byte_reader_guard);slot_t result=wmsi_authoring_windows((const TWangStr *)(intptr_t)request,(const TWangStr *)(intptr_t)scratch);ReleaseSRWLockExclusive(&t_byte_reader_guard);return result;
#else
 (void)request;(void)scratch;return wang_result_new(1,(slot_t)(intptr_t)t_wstr_new("Unsupported",11));
#endif
}
