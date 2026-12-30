/* Private Dev session admission for the Win64 stock runtime. No discovery,
 * ACL changes, token generation, output, account-name lookup or DLL lookup.
 * Hold each path component until the fixed token has passed both checks. */
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0A00
#endif
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <winternl.h>
#include <aclapi.h>
#include "PrivateSessionWindows.h"

#define SESSION_PATH_BYTES 2048u
#define SESSION_HANDLES (SESSION_PATH_BYTES / 2u + 6u)

typedef struct {
    WCHAR path[SESSION_PATH_BYTES + 4];
    HANDLE held[SESSION_HANDLES];
    DWORD used;
    DWORD volume;
} SessionRoot;

typedef union {
    TOKEN_USER account;
    BYTE buffer[sizeof(TOKEN_USER) + SECURITY_MAX_SID_SIZE];
} SessionIdentity;

static int session_identity(SessionIdentity *identity) {
    HANDLE process_token = NULL;
    DWORD used = 0;
    if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &process_token)) return 0;
    BOOL ok = GetTokenInformation(process_token, TokenUser, identity->buffer,
                                  (DWORD)sizeof(identity->buffer), &used);
    if (!CloseHandle(process_token) || !ok || used < sizeof(TOKEN_USER)) return 0;
    PSID user = identity->account.User.Sid;
    return user && IsValidSid(user);
}

/* Require a single ordinary owner allow ACE, without generic bits, object
 * restrictions or additional trustees. Directories must explicitly protect
 * inheritable access. A file may inherit it or protect the exact same grant. */
static int session_acl(HANDLE file, PSID user, int directory) {
    PSECURITY_DESCRIPTOR descriptor = NULL;
    PSID owner = NULL;
    PACL acl = NULL;
    SECURITY_DESCRIPTOR_CONTROL control;
    DWORD revision;
    void *raw_ace = NULL;
    int ok = 0;
    if (GetSecurityInfo(file, SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                        &owner, NULL, &acl, NULL, &descriptor) != ERROR_SUCCESS ||
        !descriptor || !owner || !acl || !IsValidSid(owner) || !EqualSid(owner, user) ||
        !GetSecurityDescriptorControl(descriptor, &control, &revision) ||
        !(control & SE_DACL_PRESENT) || !IsValidAcl(acl) || acl->AceCount != 1 ||
        !GetAce(acl, 0, &raw_ace) || !raw_ace) goto done;
    const ACCESS_ALLOWED_ACE *ace = (const ACCESS_ALLOWED_ACE *)raw_ace;
    if (ace->Header.AceType != ACCESS_ALLOWED_ACE_TYPE ||
        ace->Header.AceSize != offsetof(ACCESS_ALLOWED_ACE, SidStart) + GetLengthSid(user) ||
        ace->Mask != FILE_ALL_ACCESS) goto done;
    if (directory) {
        if (!(control & SE_DACL_PROTECTED) ||
            ace->Header.AceFlags != (OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE)) goto done;
    } else {
        BYTE required = (control & SE_DACL_PROTECTED) ? 0 : INHERITED_ACE;
        if (ace->Header.AceFlags != required) goto done;
    }
    PSID trustee = (PSID)&ace->SidStart;
    ok = IsValidSid(trustee) && EqualSid(user, trustee);
done:
    if (descriptor) LocalFree(descriptor);
    return ok;
}

static int session_object(HANDLE file, DWORD volume, int directory) {
    BY_HANDLE_FILE_INFORMATION info;
    if (GetFileType(file) != FILE_TYPE_DISK ||
        !GetFileInformationByHandle(file, &info) || info.dwVolumeSerialNumber != volume ||
        (info.dwFileAttributes & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DEVICE |
                                  FILE_ATTRIBUTE_OFFLINE)) ||
        !!(info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != directory) return 0;
    return directory || (info.nNumberOfLinks == 1 && !info.nFileSizeHigh && info.nFileSizeLow == 64);
}

static int session_drive(SessionRoot *root, WCHAR letter) {
    if (letter >= L'a' && letter <= L'z') letter -= L'a' - L'A';
    if (letter < L'A' || letter > L'Z') return 0;
    WCHAR drive[4] = {letter, L':', L'\\', 0};
    UINT kind = GetDriveTypeW(drive);
    if (kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE) return 0;
    HANDLE file = CreateFileW(drive, FILE_READ_ATTRIBUTES | FILE_TRAVERSE,
                              FILE_SHARE_READ, NULL, OPEN_EXISTING,
                              FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS, NULL);
    if (!file || file == INVALID_HANDLE_VALUE) return 0;
    root->held[root->used++] = file;
    WCHAR format[16], actual[8];
    DWORD flags;
    /* Pin the drive itself. Refuse mapped subdirectory aliases that would
     * hide uninspected parent components above the nominal drive root. */
    if (GetFinalPathNameByHandleW(file, actual, 8, FILE_NAME_NORMALIZED | VOLUME_NAME_DOS) != 7 ||
        actual[0] != L'\\' || actual[1] != L'\\' || actual[2] != L'?' || actual[3] != L'\\' ||
        actual[4] != letter || actual[5] != L':' || actual[6] != L'\\') return 0;
    if (!GetVolumeInformationByHandleW(file, NULL, 0, &root->volume, NULL, &flags, format, 16) ||
        !(flags & FILE_PERSISTENT_ACLS) || format[0] != L'N' || format[1] != L'T' ||
        format[2] != L'F' || format[3] != L'S' || format[4]) return 0;
    return session_object(file, root->volume, 1);
}

/* Resolve exactly one name relative to a previously verified directory
 * handle. No check/open race through a newly replaced ancestor. */
static int session_child(SessionRoot *root, HANDLE parent, const WCHAR *name, DWORD units,
                         int directory, int private_acl) {
    if (!units || units > 255 || root->used >= SESSION_HANDLES) return 0;
    UNICODE_STRING part;
    part.Length = part.MaximumLength = (USHORT)(units * sizeof(WCHAR));
    part.Buffer = (PWSTR)name;
    OBJECT_ATTRIBUTES attributes;
    InitializeObjectAttributes(&attributes, &part, OBJ_CASE_INSENSITIVE, parent, NULL);
    IO_STATUS_BLOCK status;
    HANDLE file = NULL;
    ACCESS_MASK access = SYNCHRONIZE | FILE_READ_ATTRIBUTES |
                         (directory ? FILE_TRAVERSE : FILE_READ_DATA);
    if (private_acl) access |= READ_CONTROL;
    ULONG options = FILE_OPEN_REPARSE_POINT | FILE_SYNCHRONOUS_IO_NONALERT |
                    (directory ? FILE_DIRECTORY_FILE : FILE_NON_DIRECTORY_FILE);
    if (NtCreateFile(&file, access, &attributes, &status, NULL, 0, FILE_SHARE_READ,
                     FILE_OPEN, options, NULL, 0) != 0 || !file || file == INVALID_HANDLE_VALUE)
        return 0;
    root->held[root->used++] = file;
    return session_object(file, root->volume, directory);
}

static int session_root(SessionRoot *root, const char *input, size_t length) {
    if (!input || length < 4 || length > SESSION_PATH_BYTES + 4) return 0;
    WCHAR *path = root->path;
    int count = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, input, (int)length,
                                    path, SESSION_PATH_BYTES + 4);
    if (count < 4) return 0;
    for (int i = 0; i < count; ++i) if (path[i] == L'/') path[i] = L'\\';
    if (path[0] == L'\\' && path[1] == L'\\' && path[2] == L'?' && path[3] == L'\\') {
        path += 4;
        length -= 4;
        count -= 4;
    }
    if (length > SESSION_PATH_BYTES || count < 4 || path[1] != L':' ||
        path[2] != L'\\' || !session_drive(root, path[0])) return 0;
    int first = 3;
    for (int i = first; i <= count; ++i) {
        WCHAR c = i == count ? L'\\' : path[i];
        if (c < 32 || c == 127 || c == L':' || c == L'*' || c == L'?' ||
            c == L'"' || c == L'<' || c == L'>' || c == L'|') return 0;
        if (c != L'\\') continue;
        if (i == first || path[i - 1] == L'.' || path[i - 1] == L' ') return 0;
        if (!session_child(root, root->held[root->used - 1], path + first,
                           (DWORD)(i - first), 1, i == count)) return 0;
        first = i + 1;
    }
    return 1;
}

static int session_verify(SessionRoot *root, DWORD base, PSID user) {
    for (DWORD i = 0; i < root->used; ++i) {
        int directory = i + 1 != root->used;
        if (!session_object(root->held[i], root->volume, directory)) return 0;
        if (i >= base && !session_acl(root->held[i], user, directory)) return 0;
    }
    return 1;
}

int32_t wg_read_private_session(const char *absolute_utf8, size_t length, uint8_t out[64]) {
    if (!out) return 0;
    SecureZeroMemory(out, 64);
    HANDLE heap = GetProcessHeap();
    SessionRoot *root = (SessionRoot *)HeapAlloc(heap, HEAP_ZERO_MEMORY, sizeof(SessionRoot));
    if (!root) return 0;
    SessionIdentity identity;
    uint8_t raw[64];
    int ok = 0;
    if (!session_identity(&identity) || !session_root(root, absolute_utf8, length)) goto done;
    PSID user = identity.account.User.Sid;
    DWORD base = root->used - 1;
    HANDLE dir = root->held[base];
    if (!session_acl(dir, user, 1) ||
        !session_child(root, dir, L"data", 4, 1, 1) ||
        !session_child(root, dir, L"cache", 5, 1, 1) ||
        !session_child(root, dir, L"tmp", 3, 1, 1) ||
        !session_child(root, dir, L"token", 5, 0, 1) ||
        !session_verify(root, base, user)) goto done;
    DWORD read = 0;
    if (!ReadFile(root->held[root->used - 1], raw, 64, &read, NULL) || read != 64 ||
        !session_verify(root, base, user)) goto done;
    for (size_t i = 0; i < 64; ++i) {
        uint8_t c = raw[i];
        if (!((c >= '0' && c <= '9') || (c >= 'a' && c <= 'f'))) goto done;
    }
    ok = 1;
done:
    while (root->used) if (!CloseHandle(root->held[--root->used])) ok = 0;
    SecureZeroMemory(root, sizeof(SessionRoot));
    if (!HeapFree(heap, 0, root)) ok = 0;
    if (ok) for (size_t i = 0; i < 64; ++i) out[i] = raw[i];
    SecureZeroMemory(raw, sizeof(raw));
    SecureZeroMemory(&identity, sizeof(identity));
    return ok;
}
