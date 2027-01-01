#!/usr/bin/env python3
"""One exact SECURE223 compact-custody materialization from reviewed R6 evidence."""
import collections,hashlib,importlib.util,json,os,pathlib,re,shutil,struct,sys
P=pathlib.Path
LINK_PATH="scripts/maintainer-arm64-signed-secure223-link-observation.py"
LINK_GIT="a4c4c040c6e93f50f0180d131602982535538d5d"
LINK_SHA="e8881505727ebabea8303aaa639a8bea67ad97cb87c74c3f521650bddb08bfc8"
PIN=json.loads(r'''{"prior_run":53096973425,"prior_commit":"6c8aa1e7eed1cc0d9a4525ebfa17e93530d6b9d4","prior_artifact":18385250395,"prior_artifact_sha256":"ea313ed9db8291344e737c88b06c6ca1b39fac8fbcc3866b2de93c2b251a07d5","match_receipt_sha256":"f8975b26f9613dc4042e6cf967bb5bb760b2cc220f9862d333a7c2067b6589d3","raw_pe":{"bytes":19900928,"sha256":"aff33c2de916e86ba413da3196f7b1a1e3981406ba3886048ec0ae7179348893"},"raw_map":{"bytes":5982773,"sha256":"1107068c61120a281c0835600b14b70a5910d2767c6b394b85a8c55280d17086"},"compact":{"bytes":3140096,"sha256":"7439fa421ba5d5dc50c7d47f760c7043ba260fa5cca9e517229c81f49cd6c19a"},"notices":{"bytes":924327,"sha256":"d6b8e65cb4292ceb8d7c1e94553ea1295e9c7b48d33b2bfa905bf12c3fb7c665"},"imports":{"bytes":6902,"sha256":"762816aad24def573089ad95831b4f9ec2452517a837da511fa992e1132dbdf1","git":"4e49633fa319d869061e82d8c1815d4c41f6fed5","count":209,"names":["ADVAPI32.dll!SystemFunction036","api-ms-win-core-synch-l1-2-0.dll!WaitOnAddress","api-ms-win-core-synch-l1-2-0.dll!WakeByAddressAll","api-ms-win-core-synch-l1-2-0.dll!WakeByAddressSingle","api-ms-win-crt-convert-l1-1-0.dll!mbrtowc","api-ms-win-crt-convert-l1-1-0.dll!strtol","api-ms-win-crt-convert-l1-1-0.dll!wcrtomb","api-ms-win-crt-environment-l1-1-0.dll!__p__environ","api-ms-win-crt-environment-l1-1-0.dll!getenv","api-ms-win-crt-filesystem-l1-1-0.dll!_lock_file","api-ms-win-crt-filesystem-l1-1-0.dll!_unlock_file","api-ms-win-crt-heap-l1-1-0.dll!_set_new_mode","api-ms-win-crt-heap-l1-1-0.dll!free","api-ms-win-crt-heap-l1-1-0.dll!malloc","api-ms-win-crt-locale-l1-1-0.dll!_configthreadlocale","api-ms-win-crt-locale-l1-1-0.dll!localeconv","api-ms-win-crt-math-l1-1-0.dll!__setusermatherr","api-ms-win-crt-math-l1-1-0.dll!atan2","api-ms-win-crt-math-l1-1-0.dll!cbrt","api-ms-win-crt-math-l1-1-0.dll!ceil","api-ms-win-crt-math-l1-1-0.dll!cos","api-ms-win-crt-math-l1-1-0.dll!exp","api-ms-win-crt-math-l1-1-0.dll!fabs","api-ms-win-crt-math-l1-1-0.dll!floor","api-ms-win-crt-math-l1-1-0.dll!sin","api-ms-win-crt-math-l1-1-0.dll!sqrt","api-ms-win-crt-math-l1-1-0.dll!tan","api-ms-win-crt-private-l1-1-0.dll!memcmp","api-ms-win-crt-private-l1-1-0.dll!memcpy","api-ms-win-crt-private-l1-1-0.dll!memmove","api-ms-win-crt-runtime-l1-1-0.dll!__p___argc","api-ms-win-crt-runtime-l1-1-0.dll!__p___argv","api-ms-win-crt-runtime-l1-1-0.dll!_assert","api-ms-win-crt-runtime-l1-1-0.dll!_configure_narrow_argv","api-ms-win-crt-runtime-l1-1-0.dll!_crt_atexit","api-ms-win-crt-runtime-l1-1-0.dll!_errno","api-ms-win-crt-runtime-l1-1-0.dll!_exit","api-ms-win-crt-runtime-l1-1-0.dll!_fpreset","api-ms-win-crt-runtime-l1-1-0.dll!_initialize_narrow_environment","api-ms-win-crt-runtime-l1-1-0.dll!_initterm","api-ms-win-crt-runtime-l1-1-0.dll!_initterm_e","api-ms-win-crt-runtime-l1-1-0.dll!_seh_filter_exe","api-ms-win-crt-runtime-l1-1-0.dll!_set_app_type","api-ms-win-crt-runtime-l1-1-0.dll!_set_invalid_parameter_handler","api-ms-win-crt-runtime-l1-1-0.dll!abort","api-ms-win-crt-runtime-l1-1-0.dll!exit","api-ms-win-crt-runtime-l1-1-0.dll!strerror","api-ms-win-crt-stdio-l1-1-0.dll!__acrt_iob_func","api-ms-win-crt-stdio-l1-1-0.dll!__p__commode","api-ms-win-crt-stdio-l1-1-0.dll!__p__fmode","api-ms-win-crt-stdio-l1-1-0.dll!__stdio_common_vfprintf","api-ms-win-crt-stdio-l1-1-0.dll!_write","api-ms-win-crt-stdio-l1-1-0.dll!fflush","api-ms-win-crt-stdio-l1-1-0.dll!fputc","api-ms-win-crt-stdio-l1-1-0.dll!setvbuf","api-ms-win-crt-string-l1-1-0.dll!memset","api-ms-win-crt-string-l1-1-0.dll!strlen","api-ms-win-crt-string-l1-1-0.dll!strnlen","api-ms-win-crt-string-l1-1-0.dll!wcslen","api-ms-win-crt-string-l1-1-0.dll!wcsnlen","api-ms-win-crt-utility-l1-1-0.dll!rand_s","bcrypt.dll!BCryptGenRandom","bcryptprimitives.dll!ProcessPrng","kernel32.dll!AcquireSRWLockExclusive","kernel32.dll!CloseHandle","kernel32.dll!CopyFileW","kernel32.dll!CreateDirectoryA","kernel32.dll!CreateDirectoryW","kernel32.dll!CreateEventA","kernel32.dll!CreateFileA","kernel32.dll!CreateFileMappingA","kernel32.dll!CreateFileW","kernel32.dll!CreateIoCompletionPort","kernel32.dll!CreateMutexA","kernel32.dll!CreatePipe","kernel32.dll!CreateProcessW","kernel32.dll!CreateSemaphoreA","kernel32.dll!CreateSymbolicLinkW","kernel32.dll!CreateThread","kernel32.dll!CreateToolhelp32Snapshot","kernel32.dll!DeleteCriticalSection","kernel32.dll!DeleteFileW","kernel32.dll!DeleteProcThreadAttributeList","kernel32.dll!DuplicateHandle","kernel32.dll!EnterCriticalSection","kernel32.dll!ExitProcess","kernel32.dll!FindClose","kernel32.dll!FindFirstFileW","kernel32.dll!FindNextFileW","kernel32.dll!FlushFileBuffers","kernel32.dll!FormatMessageW","kernel32.dll!FreeEnvironmentStringsW","kernel32.dll!FreeLibrary","kernel32.dll!GetCommandLineW","kernel32.dll!GetConsoleMode","kernel32.dll!GetConsoleOutputCP","kernel32.dll!GetCurrentDirectoryW","kernel32.dll!GetCurrentProcess","kernel32.dll!GetCurrentThreadId","kernel32.dll!GetDriveTypeW","kernel32.dll!GetEnvironmentStringsW","kernel32.dll!GetEnvironmentVariableA","kernel32.dll!GetEnvironmentVariableW","kernel32.dll!GetExitCodeProcess","kernel32.dll!GetFileAttributesExW","kernel32.dll!GetFileAttributesW","kernel32.dll!GetFileInformationByHandle","kernel32.dll!GetFileInformationByHandleEx","kernel32.dll!GetFileSizeEx","kernel32.dll!GetFileType","kernel32.dll!GetFinalPathNameByHandleW","kernel32.dll!GetFullPathNameW","kernel32.dll!GetLastError","kernel32.dll!GetModuleHandleW","kernel32.dll!GetProcAddress","kernel32.dll!GetProcessHeap","kernel32.dll!GetQueuedCompletionStatusEx","kernel32.dll!GetStdHandle","kernel32.dll!GetSystemTimeAsFileTime","kernel32.dll!GetSystemTimePreciseAsFileTime","kernel32.dll!GetThreadId","kernel32.dll!GetTickCount64","kernel32.dll!GetVolumeInformationByHandleW","kernel32.dll!GlobalMemoryStatusEx","kernel32.dll!HeapAlloc","kernel32.dll!HeapFree","kernel32.dll!HeapReAlloc","kernel32.dll!InitializeCriticalSection","kernel32.dll!InitializeProcThreadAttributeList","kernel32.dll!IsProcessorFeaturePresent","kernel32.dll!LeaveCriticalSection","kernel32.dll!LoadLibraryA","kernel32.dll!LoadLibraryExW","kernel32.dll!MapViewOfFile","kernel32.dll!Module32FirstW","kernel32.dll!Module32NextW","kernel32.dll!MoveFileExW","kernel32.dll!MultiByteToWideChar","kernel32.dll!PeekNamedPipe","kernel32.dll!PostQueuedCompletionStatus","kernel32.dll!QueryPerformanceCounter","kernel32.dll!QueryPerformanceFrequency","kernel32.dll!ReadFile","kernel32.dll!ReleaseMutex","kernel32.dll!ReleaseSRWLockExclusive","kernel32.dll!ReleaseSemaphore","kernel32.dll!RemoveDirectoryW","kernel32.dll!SetCurrentDirectoryW","kernel32.dll!SetEvent","kernel32.dll!SetFileCompletionNotificationModes","kernel32.dll!SetFileInformationByHandle","kernel32.dll!SetFilePointerEx","kernel32.dll!SetFileTime","kernel32.dll!SetHandleInformation","kernel32.dll!SetLastError","kernel32.dll!SetUnhandledExceptionFilter","kernel32.dll!Sleep","kernel32.dll!SleepConditionVariableSRW","kernel32.dll!TerminateProcess","kernel32.dll!TlsAlloc","kernel32.dll!TlsGetValue","kernel32.dll!TlsSetValue","kernel32.dll!UnmapViewOfFile","kernel32.dll!UpdateProcThreadAttribute","kernel32.dll!VirtualAlloc","kernel32.dll!VirtualFree","kernel32.dll!VirtualProtect","kernel32.dll!VirtualQuery","kernel32.dll!WaitForSingleObject","kernel32.dll!WakeAllConditionVariable","kernel32.dll!WideCharToMultiByte","kernel32.dll!WriteConsoleW","kernel32.dll!WriteFile","ntdll.dll!NtCancelIoFileEx","ntdll.dll!NtCreateFile","ntdll.dll!NtDeviceIoControlFile","ntdll.dll!NtWriteFile","ntdll.dll!RtlCaptureContext","ntdll.dll!RtlLookupFunctionEntry","ntdll.dll!RtlNtStatusToDosError","ntdll.dll!RtlRestoreContext","ntdll.dll!RtlUnwindEx","ntdll.dll!RtlVirtualUnwind","ws2_32.dll!WSACleanup","ws2_32.dll!WSAGetLastError","ws2_32.dll!WSAIoctl","ws2_32.dll!WSAPoll","ws2_32.dll!WSASendMsg","ws2_32.dll!WSASocketW","ws2_32.dll!WSAStartup","ws2_32.dll!accept","ws2_32.dll!bind","ws2_32.dll!closesocket","ws2_32.dll!connect","ws2_32.dll!freeaddrinfo","ws2_32.dll!getaddrinfo","ws2_32.dll!getpeername","ws2_32.dll!getsockname","ws2_32.dll!getsockopt","ws2_32.dll!inet_ntop","ws2_32.dll!ioctlsocket","ws2_32.dll!listen","ws2_32.dll!recv","ws2_32.dll!recvfrom","ws2_32.dll!send","ws2_32.dll!sendto","ws2_32.dll!setsockopt","ws2_32.dll!shutdown","ws2_32.dll!socket"]},"exports":{"bytes":3773,"sha256":"b3ac910757d3d9ac097e3719b71774c38590b33bacc889f5d073c6744c6636d0","git":"89bbddf75608e6296f6bad2b8da52f9a0b942f66","count":223},"security_semantic_sha256":"1ac2f46579fc5edb3eb8835eea73b34f5767dc21b6610f003eb917ef4f4190fb","typed_map_sha256":"5f29ac7224403948c7e7660e1c85b752c58dd09a7a6b49189c3c615952c7e679","objects":{"crypto.c.obj":{"bytes":1966,"sha256":"31c841e852690c22e6f534c1043e7c1fe91f52aa7196e1293b79ab6c906d7222"},"h2.c.obj":{"bytes":3553,"sha256":"a8d6921cf5483dc4174dc2d99f9066c8a424ddb9eccd04e5d0ef98d6fe8cdad8"},"h3.c.obj":{"bytes":2673,"sha256":"abfb9819d0a3544660507a8d86a2238b5756eddca47e1096d1cc545a03a8780b"},"log_runtime.c.obj":{"bytes":35427,"sha256":"e5aad75b06eda03240acd22173a2a53c9681e315ba2693a0ef7e601b7ab7a7f5"},"runtime_types.c.obj":{"bytes":372252,"sha256":"8b7ff08713ba2fef6f57c0f682aa5408070ea5665e2097e847d8084d4dff7d7c"},"sync_runtime.c.obj":{"bytes":18457,"sha256":"9a5c1e97b8323e4e4bd776aa98533268825760006aa1e5cb6d295080bf4658b9"},"tls.c.obj":{"bytes":3346,"sha256":"a1a04d2c5587dcdfa0d5dd9fdaa79d5866ecba5d6cd90003fb5616793a3815dc"},"win_arm64_base_runtime.c.obj":{"bytes":124376,"sha256":"d345aba7a69cc3659201f3f4f6151777043a9f2113a7e77cf2fa75e534274e84"},"win_arm64_secure_slots.S.obj":{"bytes":16790103,"sha256":"8e48da94fe74f5a34da01ac92c5062dc48991f7aaedd7fe6a2df81e99c7a9b3a"}},"attribute_parts":{"iat":{"count":209,"rows_sha256":"cee9b25c6ba3c6dd4fb3e28a6f59ce8df46749bf7c3faea58684c38632e964c1"},"loads":{"count":147,"rows_sha256":"079c0ca3bce7d2ad0dbd2ff341d5876b59ebbea72078e46be2970bc5e9d9de14"},"map_owners":{"count":249,"rows_sha256":"bb976ef6a274919e32471e2586f222dca79a26dc579093ca4b07d703fff0573b"},"map_rows":{"count":16574,"rows_sha256":"d0e9ba434019b264a8382f8e2c6b3f5623139cb7d7a76996a2ae344bdb9afd91"},"members":{"count":8558,"rows_sha256":"caf55eb50d483df8ed8deea5f12590cb7cf1200c170c781846626226ae54c1ef"},"reading":{"count":265,"rows_sha256":"c6ab4ef3c332700577d6ba0711f6b4b64e9a0b72a57977d2a44f963fda66c11c"},"unparsed_loads":{"count":99,"rows_sha256":"dc1c42a36cf5308694f305a9621c40f639af5c1bd56f242e6e902fc04e9a6a23"}},"generated_groups":{"groups":[{"archive":"libwang_secure_stock_runtime.a","name":"bcryptprimitives.dll","ordinary":6,"map_count":2},{"archive":"libwang_secure_stock_runtime.a","name":"kernel32.dll","ordinary":6,"map_count":133},{"archive":"libwang_secure_stock_runtime.a","name":"ntdll.dll","ordinary":3,"map_count":10},{"archive":"libwang_secure_stock_runtime.a","name":"ws2_32.dll","ordinary":3,"map_count":52},{"archive":"libwang_secure_stock_runtime.a","name":"api-ms-win-core-synch-l1-2-0.dll","ordinary":6,"map_count":6},{"archive":"libntdll.a","name":"ntdll.dll","ordinary":3,"map_count":8},{"archive":"libbcrypt.a","name":"bcrypt.dll","ordinary":3,"map_count":2},{"archive":"libadvapi32.a","name":"ADVAPI32.dll","ordinary":3,"map_count":2},{"archive":"libucrt.a","name":"api-ms-win-crt-convert-l1-1-0.dll","ordinary":15,"map_count":6},{"archive":"libucrt.a","name":"api-ms-win-crt-environment-l1-1-0.dll","ordinary":7,"map_count":4},{"archive":"libucrt.a","name":"api-ms-win-crt-filesystem-l1-1-0.dll","ordinary":73,"map_count":4},{"archive":"libucrt.a","name":"api-ms-win-crt-heap-l1-1-0.dll","ordinary":5,"map_count":6},{"archive":"libucrt.a","name":"api-ms-win-crt-locale-l1-1-0.dll","ordinary":5,"map_count":4},{"archive":"libucrt.a","name":"api-ms-win-crt-math-l1-1-0.dll","ordinary":53,"map_count":22},{"archive":"libucrt.a","name":"api-ms-win-crt-runtime-l1-1-0.dll","ordinary":9,"map_count":34},{"archive":"libucrt.a","name":"api-ms-win-crt-stdio-l1-1-0.dll","ordinary":91,"map_count":17},{"archive":"libucrt.a","name":"api-ms-win-crt-string-l1-1-0.dll","ordinary":59,"map_count":10},{"archive":"libucrt.a","name":"api-ms-win-crt-utility-l1-1-0.dll","ordinary":9,"map_count":1},{"archive":"libucrt.a","name":"api-ms-win-crt-private-l1-1-0.dll","ordinary":5,"map_count":6},{"archive":"libkernel32.a","name":"KERNEL32.dll","ordinary":3,"map_count":83}],"count":367,"candidate_sha256":"7967c098ddb0323c37192cd5d6eacfedd6948f49af43c38f86a686a126cdc598"},"stable_receipts":{"SecureLinkEhProof.json":"c802ab100a19b09d2d477e2e03fd4a129b85f8876f338b741f9209d0439d2ac4","SecureLinkUnwindExecutable.json":"b27b9af44c4c6394a3ccac883ee7ced367e9a816ed7f47fe3c723916ce8e2fcf","SecureLinkExceptionalImports.json":"f6b953df85ba0871cc5e6a21a52f9f7a411b1e815d72a78866423ee1e406b0c8","SecureLinkNoticeAggregate.json":"b31fd5953d8d778d402835a870aa2ea80fc8c8fd33bd6a1603fd70e18ba08a19","SecureLinkSecurity1.json":"6a92a07b954485e076b84ed6834d51379704dbba254089213757a019c6a0b576","SecureLinkExtraCrt.json":"802fc4c4188d5b4c712645b8c8a59ec1a930f302e96b4751b4b8df25da104079","SecureLinkUnwindDefinitions.json":"ba533a19db85d280eece012665aa29c95b4b290c236b9dcff9bd4fbd6cbe520f"}}''')
def need(ok,why):
    if not ok:raise RuntimeError(why)
def sha(b):return hashlib.sha256(b).hexdigest()
def git(b):return hashlib.sha1(("blob "+str(len(b))+"\0").encode()+b).hexdigest()
def ident(b):return {"bytes":len(b),"sha256":sha(b)}
def canonical(x):return json.dumps(x,sort_keys=True,separators=(",",":"),ensure_ascii=True).encode()
def read(p,cap):
    need(p.is_file() and not p.is_symlink() and p.resolve(strict=True)==p and 0<p.stat().st_size<=cap,"exact regular owned input")
    return p.read_bytes()
def load_link(repo):
    path=repo/LINK_PATH;b=read(path,512<<10);need(git(b)==LINK_GIT and sha(b)==LINK_SHA,"exact previously published R6 semantic producer")
    spec=importlib.util.spec_from_file_location("signed_secure223_r6",path);need(spec is not None and spec.loader is not None,"exact R6 module")
    m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m
def generated_coff_shape(link,body,dll,archive):
    # Full raw-byte parity with exact LLVM COFFImportFile.cpp generator
    # (Git5ef5ea31), never admit an arbitrary non-executable object.
    def header(n,off,count):return struct.pack("<HHIIIHH",0xaa64,n,0,off,count,0,0)
    def section(name,n,off,rel=0,rc=0,flags=0):
        return struct.pack("<8sIIIIIIHHI",name.encode(),0,0,n,off,rel,0,rc,0,flags)
    def sym(name,sect,storage,aux=0,value=0):
        if isinstance(name,int):nm=struct.pack("<II",0,name)
        else:nm=name.encode("ascii")
        return struct.pack("<8sIhHBB",nm,value,sect,0,storage,aux)
    def strings(values):
        out=b"".join(x.encode("ascii")+b"\0" for x in values)
        return struct.pack("<I",4+len(out))+out
    lib=P(dll).stem;desc="__IMPORT_DESCRIPTOR_"+lib;null="__NULL_IMPORT_DESCRIPTOR";thunk="\x7f"+lib+"_NULL_THUNK_DATA"
    if archive=="libwang_secure_stock_runtime.a":
        need(dll in ("bcryptprimitives.dll","kernel32.dll","ntdll.dll","ws2_32.dll","api-ms-win-core-synch-l1-2-0.dll"),"exact R16 WHOLEARCHIVE DLL cohort")
        # Rust1.97 ar_archive_writer0.5.1 explicitly receives whole_archive_compat=true.
        # All 24 R16 exact raw descriptor/null/thunk identities match this mode.
        null+="_"+lib
    else:need(archive in ("libntdll.a","libbcrypt.a","libadvapi32.a","libucrt.a","libkernel32.a"),"exact signed MSYS generated import cohort")
    ld=len(dll.encode("ascii"))+1;off=20+2*40
    descriptor=header(2,off+20+30+ld,7)+section(".idata$2",20,off,off+20,3,0xc0300040)+section(".idata$6",ld,off+20+30,flags=0xc0200040)+bytes(20)
    descriptor+=b"".join(struct.pack("<IIH",r,i,2) for r,i in ((12,2),(0,3),(16,4)))+dll.encode("ascii")+b"\0"
    descriptor+=sym(4,1,2)+sym(".idata$2",1,104)+sym(".idata$6",2,3)+sym(".idata$4",0,104)+sym(".idata$5",0,104)+sym(4+len(desc)+1,0,2)+sym(4+len(desc)+1+len(null)+1,0,2)+strings([desc,null,thunk])
    null_descriptor=header(1,80,1)+section(".idata$3",20,60,flags=0xc0300040)+bytes(20)+sym(4,1,2)+strings([null])
    null_thunk=header(2,116,1)+section(".idata$5",8,100,flags=0xc0400040)+section(".idata$4",8,108,flags=0xc0400040)+bytes(16)+sym(4,1,2)+strings([thunk])
    for name,expect,defined in (("import-descriptor",descriptor,[desc]),("null-import-descriptor",null_descriptor,[null]),("null-thunk",null_thunk,[thunk])):
        if body==expect:return {"shape":name,"defined":defined,"references":[]}
    # LLVM createWeakExternal exact one empty .drectve section and five
    # symbol records, including the weak aux SEARCH_ALIAS=3 record.
    if len(body)>=150:
        sections,syms=link.coff_member_sections(body)
        if len(sections)==1 and sections[1]["name"]==".drectve" and set(syms)=={0,1,2,3}:
            target=syms[2]["name"];alias=syms[3]["name"]
            if target and alias and target!=alias and all(32<=ord(c)<=126 for c in target+alias):
                weak=header(1,60,5)+section(".drectve",0,0,flags=0xa00)+sym("@comp.id",-1,3)+sym("@feat.00",-1,3)+sym(4,0,2)+sym(4+len(target)+1,0,105,1)+struct.pack("<II",2,3)+bytes(10)+strings([target,alias])
                if body==weak:return {"shape":"weak-external-search-alias","defined":[alias],"references":[target]}
    raise RuntimeError("unreviewed signed ordinary import member shape")

def rows_from(evidence,ref):
    out=[]
    for x in ref["parts"]:
        b=read(evidence/x["leaf"],512<<10);need(ident(b)=={k:x[k] for k in ("bytes","sha256")},"exact actual member evidence chunk")
        out+=json.loads(b)
    need(len(out)==ref["count"] and sha(canonical(out))==ref["rows_sha256"],"exact actual member evidence rows")
    return out

def generated_gate(link,p,c,paths,evidence,a):
    where={"stage":"exact-candidate-roster"}
    try:return generated_gate_checked(link,p,c,paths,evidence,a,where)
    except Exception as ex:
        # Fixed bounded context only: no candidate bodies, arbitrary traceback,
        # environment, paths, or raw executable bytes.
        fixed={"exact actual member evidence chunk","exact actual member evidence rows","exact R6 all ambiguous ordinary candidate identities","exact DLL generator group","exact signed input group archive path","actual signed group member raw identity","exact group short import source","ordinary group native class","exact R6 candidate row","exact R16 WHOLEARCHIVE DLL cohort","exact signed MSYS generated import cohort","unreviewed signed ordinary import member shape","all exact candidate bodies generate metadata only","exact generated/short map symbol owner","exact group map row reconciliation","exact R6 two generated weak alias causes","exact raw Loaded weak alias cause","exact unique generated weak alias cause member","exact terminal named signed short import","exact terminal actual PE IAT owner","exact generated weak alias/terminal thunk map parity"}
        reason=str(ex) if isinstance(ex,RuntimeError) and str(ex) in fixed else "unclassified bounded generated metadata predicate"
        link.emit(evidence,"SecureLinkGeneratedFailure.json",{"context":where,"reason":reason,"exception_type":type(ex).__name__})
        raise
def generated_gate_checked(link,p,c,paths,evidence,a,where):
    attr=a["attribute_parts"];member_rows=rows_from(evidence,attr["members"]);owners=rows_from(evidence,attr["map_owners"]);maps=rows_from(evidence,attr["map_rows"]);loads=rows_from(evidence,attr["loads"]);iat=rows_from(evidence,attr["iat"])
    grouped=collections.defaultdict(list)
    for x in member_rows:
        if x["kind"]=="AA64-coff":grouped[x["archive"],x["name"]].append(x)
    counts={(x["archive"],x["member"]):x["count"] for x in owners}
    groups=[{"archive":k[0],"name":k[1],"ordinary":len(v),"map_count":counts[k]} for k,v in grouped.items() if k in counts and len(v)>1]
    raw_candidates=[x for k,v in grouped.items() if k in counts and len(v)>1 for x in v]
    prior=PIN["generated_groups"]
    need(groups==prior["groups"] and len(raw_candidates)==prior["count"]==367 and sha(canonical(raw_candidates))==prior["candidate_sha256"],"exact R6 all ambiguous ordinary candidate identities")
    proofs=[];ar_cache={};mapgroups={};generated={};shorts={}
    for k in groups:
        an,n=k["archive"],k["name"];key=(an,n)
        where.clear();where.update({"stage":"archive-catalog","archive":an,"basename":n})
        need(n.lower().endswith(".dll") and n==P(n).name,"exact DLL generator group")
        if an not in ar_cache:
            pp=[x for x in paths if x.name==an];need(len(pp)==1,"exact signed input group archive path")
            b=read(pp[0],link.ARCHIVE["bytes"] if an=="libwang_secure_stock_runtime.a" else 32_000_000)
            ar_cache[an]=(b,p.members(c,b))
        b,allrows=ar_cache[an];short=[];members=[]
        for v in allrows:
            if v["name"]!=n:continue
            where.update({"stage":"member-identity","index":v["index"],"bytes":v["bytes"],"sha256":v["sha256"],"kind":v["kind"]})
            body=b[v["offset"]:v["offset"]+v["bytes"]];need(ident(body)=={k:v[k] for k in ("bytes","sha256")},"actual signed group member raw identity")
            if v["kind"]=="AA64-short-import":
                h=p.signed_short_import_header(body);need(h["named_import"]==v["import"],"exact group short import source")
                short.append(h);continue
            need(v["kind"]=="AA64-coff","ordinary group native class")
            old=[x for x in grouped[key] if x["index"]==v["index"]]
            need(len(old)==1 and old[0]=={"archive":an,**{k:w for k,w in v.items() if k not in ("symbols","external_symbols")}},"exact R6 candidate row")
            where["stage"]="full-generator-shape"
            result=generated_coff_shape(link,body,n,an)
            members.append({"member":old[0],"generator":result})
        where.clear();where.update({"stage":"group-map","archive":an,"basename":n,"ordinary_count":len(members),"short_count":len(short)})
        need(len(members)==k["ordinary"] and short,"all exact candidate bodies generate metadata only")
        generated[key]=members;shorts[key]=short
        allowed=set()
        for v in members:allowed.update(v["generator"]["defined"])
        for h in short:
            allowed.add("__imp_"+h["symbol"])
            if h["type"] in (0,2):allowed.add(h["symbol"])
        matched=[]
        for row in maps:
            m=re.match(r"^\s+[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}\s+(\S+)\s+([0-9A-Fa-f]{16})\s+(\S+)",row["raw"])
            if m and m[3]==P(an).stem+":"+n:
                where.update({"map_line":row["line"],"map_symbol":m[1][:256]})
                need(m[1] in allowed,"exact generated/short map symbol owner")
                matched.append({"line":row["line"],"symbol":m[1],"va":int(m[2],16)})
        need(len(matched)==k["map_count"],"exact group map row reconciliation")
        mapgroups[key]=matched
        proofs.append({"group":k,"members":members,"actual_map":matched,"scope":"all ordinary candidates are exact generated metadata; map name does not select individual occurrence"})
    expected={
        ("libucrt.a","api-ms-win-crt-runtime-l1-1-0.dll","_XcptFilter"):(149,"_seh_filter_exe"),
        ("libucrt.a","api-ms-win-crt-stdio-l1-1-0.dll","write"):(923,"_write"),
    }
    where.clear();where["stage"]="exact-weak-causes"
    causes=[x for x in loads if (x["archive"],x["name"]) in generated]
    need(len(causes)==2 and {(x["archive"],x["name"],x["symbol"]) for x in causes}==set(expected),"exact R6 two generated weak alias causes")
    aliases=[]
    for x in causes:
        key=(x["archive"],x["name"]);alias=x["symbol"];line,target=expected[(*key,alias)]
        where.clear();where.update({"stage":"weak-terminal","archive":key[0],"basename":key[1],"symbol":alias,"line":line})
        need(x["line"]==line and x["candidates"]==[],"exact raw Loaded weak alias cause")
        cand=[v for v in generated[key] if v["generator"]=={"shape":"weak-external-search-alias","defined":[alias],"references":[target]}]
        need(len(cand)==1,"exact unique generated weak alias cause member")
        target_headers=[h for h in shorts[key] if h["symbol"]==target and h["type"]==0 and h["name_type"]==1 and h["named_import"]==key[1]+"!"+target]
        need(len(target_headers)==1,"exact terminal named signed short import")
        ir=[v for v in iat if v["named"]==key[1]+"!"+target and v["archive"]==key[0] and v["member"]==key[1]]
        need(len(ir)==1 and ir[0]["symbol"]=="__imp_"+target and len(ir[0]["candidates"])==1 and ir[0]["candidates"][0]["header"]==target_headers[0],"exact terminal actual PE IAT owner")
        alias_map=[v for v in mapgroups[key] if v["symbol"]==alias];target_map=[v for v in mapgroups[key] if v["symbol"]==target]
        need(len(alias_map)<=1 and len(target_map)<=1 and (not alias_map or len(target_map)==1 and alias_map[0]["va"]==target_map[0]["va"]),"exact generated weak alias/terminal thunk map parity")
        aliases.append({"loaded":x,"member":cand[0],"terminal_iat":ir[0],"alias_map":alias_map,"target_map":target_map})
    data={"format":"wang-win-arm64-secure223-generated-ordinary-metadata/1","candidate_count":367,"candidate_sha256":prior["candidate_sha256"],"groups":proofs,"actual_aliases":aliases,"generator_source_git":"5ef5ea310766f110bc83b52395e87e69312fc87b","rust_wholearchive_source":{"rust_commit":"2d8144b7880597b6e6d3dfd63a9a9efae3f533d3","archive_rs_git":"ba811825dce233fd7e3486b1e4e7925aec35df99","cargo_lock_git":"059b203fb06c4335d14ec2dcfda935c1edddbe40","crate":"ar_archive_writer-0.5.1","crate_checksum":"7eb93bbb63b9c227414f6eb3a0adfddca591a8ce1e9b60661bb08969b87e340b","coff_import_file_rs_git":"fbc76b0d1c298a46d7fd379f8ee3b9e072743a6f","whole_archive_compat":True},"alias_source":{"commit":"1ab7bf398d6e72d16186026ec47b37768bfe57eb","runtime_def_git":"a500af3ee59bda8bb6cea1f1ce7e66dea9874aed","stdio_def_git":"5c1669134dc054667061f9bf356313094ec87a6d"},"scope":"all exact ordinary candidate bodies verified generated metadata, not individual occurrence authority; exact actual weak terminal IAT proofs"}
    where.clear();where["stage"]="emit-generated-metadata"
    return link.emit(evidence,"SecureLinkGeneratedMetadata.json",data)

def notice_text(link,repo,root,ctx):
    prior=read(ctx["notices"],link.NOTICES["bytes"]);need(ident(prior)==link.NOTICES,"exact R16 notice")
    unw=read(root/"secure-unwind-input"/"selected"/link.UNWIND_NOTICE,16706)
    need(ident(unw)=={k:link.UNWIND_PACKAGE["notice"][k] for k in ("bytes","sha256")},"actual signed libunwind license")
    sup=read(repo/"scripts/package-1.1.0/WindowsArm64SignedBase214NoticeSupplement.txt",35026)
    need(ident(sup)=={"bytes":35026,"sha256":"78fa8df95d3c4ac450122bd993dfaf4929126a733dafaafc29bd798ad534b955"} and git(sup)=="3dc3762fc965bf5ccb4b75d1c0338fb7346c5e2d","exact reviewed source supplements")
    body=prior+b"\n\n=== LLVM libunwind 23.1.8 signed package license ===\n"+unw+b"\n\n=== Reviewed MinGW / Clang / Zig upstream source supplements ===\n"+sup
    need(ident(body)==PIN["notices"],"exact R6 actual complete notice aggregate bytes")
    return body

def materialize(repo,root,enabled):
    need(repo.resolve(strict=True)==repo and root.resolve(strict=True)==root and type(enabled) is bool,"exact owned materialization root")
    evidence=root/"evidence";link=load_link(repo);eco=link.module(repo,"scripts/maintainer-arm64-secure-archive-materialize-r16.py");eco.owner_bytes(root)
    originals,src,names,past=link.source(repo);p=link.module(repo,"scripts/maintainer-arm64-signed-provider.py");c=link.module(repo,"scripts/maintainer-arm64-msys2-input-custody.py")
    signed=link.module(repo,"scripts/maintainer-arm64-signed-profile-pe.py");renderer=link.module(repo,"scripts/build-aot-windows-arm64-base-stock.py")
    try:
        unwind=link.prepare_unwind(repo,root,evidence)
        ctx=eco.materialize(repo,root)
        actual=json.loads(read(ctx["receipt"],128<<10))
        need(actual["format"]=="wang-win-arm64-secure-archive-materialization/1" and actual["current_run"]==os.environ["GITHUB_RUN_ID"] and actual["current_attempt"]==os.environ["GITHUB_RUN_ATTEMPT"] and actual["current_candidate"]==os.environ["CANDIDATE"] and actual["exact_prior_raw_archive"] is True and actual["build_passes"]==1 and actual["archive"]==link.ARCHIVE and actual["notices"]==link.NOTICES and actual["provenance"]==link.PROVENANCE and actual["executed_PE"] is False and actual["provider_release"] is False and actual["redistributionAuthorized"] is False,"exact R16 one-build archive receipt")
        link.emit(evidence,"SecureLinkArchiveMaterialization.json",actual)
        for leaf in ("SecureMaterializationToolObserved.json","SecureMaterializationRingObserved.json","SecureMaterializationProvenanceObserved.json","SecureMaterializationObserved.json"):
            link.emit(evidence,"SecureLink"+leaf,json.loads(read(ctx["evidence"]/leaf,64<<10)))
        extra_native=[unwind,*link.prepare_extra_crt(repo,root,evidence,ctx)]
        tools=root/"secure-link-tools";p.fresh(tools)
        prefix=ctx["rust_prefix"];rustlld=prefix/"lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"
        ziglaunch,zl=p.tool_launch(ctx["zig"],ctx["zigroot"],None,tools,"zig")
        rustlaunch,rl=p.tool_launch(rustlld,prefix,prefix/"lib",tools,"rust-lld")
        zv=p.run(ziglaunch+["version"],tools,p.child_env(tools),tools/"secure-zig-version.log",30).decode("ascii").strip()
        lv=p.run(rustlaunch+["-flavor","link","--version"],tools,p.child_env(tools),tools/"secure-lld-version.log",30).decode("utf-8").strip()
        need(zv=="0.14.1" and re.search(r"\bLLD 22\.1\.6\b",lv,re.I),"exact signed compiler/linker")
        link.emit(evidence,"SecureLinkTools.json",{"zig":zl,"rust_lld":rl,"zig_version":zv,"lld_version":lv})
        provenance=json.loads(read(ctx["provenance"],link.PROVENANCE["bytes"]));resource=ctx["zigroot"]/"lib/include";link.secure_notice_aggregate(repo,root,evidence,ctx["notices"],resource)
        work=root/"secure-link-repeat";need(not work.exists() and not work.is_symlink(),"fresh one secure link")
        link.emit(evidence,"SecureLinkSource.json",{"source_git":link.PINS,"original":{k:ident(v) for k,v in originals.items()},"generated":{k:ident(v) for k,v in src.items()},"archive":link.ARCHIVE,"archive_notice":link.NOTICES,"archive_provenance":link.PROVENANCE,"exports":names})
        a,raw,mapbytes,compact=link.link_once(p,c,signed,renderer,src,names,past,ctx["archive"],ctx["packages_root"],resource,ziglaunch,rustlaunch,work,evidence,1,provenance,extra_native)
        need(link.source(repo)==(originals,src,names,past),"exact frozen source no drift")
        need(all(a[k]==PIN[k] for k in ("raw_pe","raw_map","compact","objects","security_semantic_sha256")) and ident(raw)==PIN["raw_pe"] and ident(mapbytes)==PIN["raw_map"] and ident(compact)==PIN["compact"],"exact prior actual R6 raw/compact/source/security")
        need(a["imports"]==PIN["imports"]["names"] and sha(canonical(a["typed_map"]))==PIN["typed_map_sha256"] and len(a["typed_map"])==223,"exact R6 typed map and named imports")
        checks=a["structural_checks"]
        need(checks["relocation_shape"] is False and all(v for k,v in checks.items() if k!="relocation_shape") and a["exact_r4_eh_field_proven"] is True and a["exact_r4_exceptional_import_count"]==50,"exact single EH proof and all other security guards")
        for k,v in PIN["attribute_parts"].items():need({q:a["attribute_parts"][k][q] for q in ("count","rows_sha256")}==v,"exact R6 member/map/IAT/selection provenance")
        for leaf,h in PIN["stable_receipts"].items():need(sha(read(evidence/leaf,512<<10))==h,"exact R6 semantic receipt "+leaf)
        paths=[ctx["archive"],*[x for x,_ in extra_native],*[ctx["packages_root"]/x for x in p.LINK if not x.startswith("OBJ:")]]
        generated=generated_gate(link,p,c,paths,evidence,a)
        imp=("\n".join(a["imports"])+"\n").encode();exp=("\n".join(names)+"\n").encode()
        need(ident(imp)=={k:PIN["imports"][k] for k in ("bytes","sha256")} and git(imp)==PIN["imports"]["git"] and len(a["imports"])==209,"exact 209 import text")
        need(ident(exp)=={k:PIN["exports"][k] for k in ("bytes","sha256")} and git(exp)==PIN["exports"]["git"] and len(names)==223,"exact 223 typed exports")
        notice=notice_text(link,repo,root,ctx)
        # Match prior archived semantic receipt exactly and independently bind
        # current generated metadata classification; no prior provider permit.
        match={"scope":"one exact materialization link matches prior two raw/compact repeats; bounded additional semantic attribution, no permit","prior_run":link.R4_PRIOR["run"],"prior_receipt_sha256":link.R4_PRIOR["receipt_sha256"],"actual_archive_builds":1,"actual_c_link_passes":1,"actual_executed":0,"raw_pe":a["raw_pe"],"raw_map":a["raw_map"],"compact":a["compact"],"import_count":len(a["imports"]),"exact_exceptional_import_count":50,"exact_eh_field_proven":True}
        matchid=link.emit(evidence,"SecureLinkR4Match.json",match);need(matchid["sha256"]==PIN["match_receipt_sha256"],"exact prior R6 actual match receipt")
        shutil.rmtree(work)
        manifest={"format":"wang-win-arm64-signed-secure223-materialization-manifest/1","prior":PIN,"source_git":link.PINS,"secure_source_helper":{"path":LINK_PATH,"git":LINK_GIT,"sha256":LINK_SHA},"actual_typed_map":a["typed_map"],"generated_ordinary_metadata":generated,"scope":"exact signed secure compact custody source/structural/notice identity, no runtime qualification or release"}
        manifest_bytes=canonical(manifest)+b"\n"
        receipt={"format":"wang-win-arm64-signed-secure223-compact-custody/1","commit":os.environ["CANDIDATE"],"tree":os.environ["EXPECTED_TREE"],"run":os.environ["GITHUB_RUN_ID"],"attempt":os.environ["GITHUB_RUN_ATTEMPT"],"prior_R6_run":PIN["prior_run"],"prior_R6_receipt_sha256":PIN["match_receipt_sha256"],"compact":PIN["compact"],"raw_pe":PIN["raw_pe"],"raw_map":PIN["raw_map"],"imports":{k:v for k,v in PIN["imports"].items() if k!="names"},"exports":PIN["exports"],"notice":ident(notice),"manifest":{**ident(manifest_bytes),"git":git(manifest_bytes)},"security_semantic_sha256":PIN["security_semantic_sha256"],"typed_map_sha256":PIN["typed_map_sha256"],"generated_ordinary_metadata":generated,"actual_archive_builds":1,"actual_normal_builds":1,"actual_shadow_links":0,"actual_tests":0,"actual_executed":0,"compact_custody_authorized":enabled,"provider_release":False}
        receipt_bytes=canonical(receipt)+b"\n"
        need(len(manifest_bytes)<=512<<10 and len(receipt_bytes)<=64<<10,"bounded exact custody manifest")
    finally:
        eco.cleanup_materialization(root)
        link.emit(evidence,"SecureLinkCleanup.json",{"scope":"fresh prior-anchor owned cleanup only","prior_anchor_removed":not eco.ANCHOR.exists() and not eco.ANCHOR.is_symlink()})
    link.emit(evidence,"SecureLinkCompactCustodyReceipt.json",receipt)
    if enabled:
        out=root/"compact-custody";need(not out.exists() and not out.is_symlink(),"fresh exact four compact-custody leaves");out.mkdir(mode=0o700)
        for n,b in (("runtime-arm64-windows-signed-secure223.exe",compact),("Secure223MaterializationManifest.json",manifest_bytes),("Secure223MaterializationReceipt.json",receipt_bytes),("Secure223-NOTICES.txt",notice)):
            with (out/n).open("xb") as f:f.write(b)
        need(len(list(out.iterdir()))==4,"exact compact-only output")
if __name__=="__main__":
    need(len(sys.argv)==4 and sys.argv[3] in ("true","false"),"exact owned root and explicit custody decision")
    repo,root=map(P,sys.argv[1:3])
    try:materialize(repo,root,sys.argv[3]=="true")
    except Exception:
        try:
            link=load_link(repo);eco=link.module(repo,"scripts/maintainer-arm64-secure-archive-materialize-r16.py");eco.owner_bytes(root)
            link.emit(root/"evidence","SecureLinkRefusal.json",{"scope":"incomplete actual secure compact custody; no runtime release"})
        except Exception:pass
        raise SystemExit("Exact secure compact materialization failed; inspect bounded evidence") from None
