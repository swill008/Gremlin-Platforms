"""F-EXPORTHANG: print every thread's stack of one process (by PID) with dbghelp + .pdb."""
import ctypes as C
import ctypes.wintypes as W
import sys

pid = int(sys.argv[1])
sympath = sys.argv[2]
k32 = C.WinDLL("kernel32", use_last_error=True)
dbg = C.WinDLL("dbghelp", use_last_error=True)

PROCESS_ALL = 0x1F0FFF
THREAD_ALL = 0x1F03FF
TH32CS_SNAPTHREAD = 4


class THREADENTRY32(C.Structure):
    _fields_ = [("dwSize", W.DWORD), ("cntUsage", W.DWORD), ("th32ThreadID", W.DWORD),
                ("th32OwnerProcessID", W.DWORD), ("tpBasePri", W.LONG),
                ("tpDeltaPri", W.LONG), ("dwFlags", W.DWORD)]


class M128A(C.Structure):
    _fields_ = [("Low", C.c_uint64), ("High", C.c_int64)]


class CONTEXT(C.Structure):
    _pack_ = 16
    _fields_ = [("P1Home", C.c_uint64), ("P2Home", C.c_uint64), ("P3Home", C.c_uint64),
                ("P4Home", C.c_uint64), ("P5Home", C.c_uint64), ("P6Home", C.c_uint64),
                ("ContextFlags", W.DWORD), ("MxCsr", W.DWORD),
                ("SegCs", W.WORD), ("SegDs", W.WORD), ("SegEs", W.WORD), ("SegFs", W.WORD),
                ("SegGs", W.WORD), ("SegSs", W.WORD), ("EFlags", W.DWORD),
                ("Dr0", C.c_uint64), ("Dr1", C.c_uint64), ("Dr2", C.c_uint64),
                ("Dr3", C.c_uint64), ("Dr6", C.c_uint64), ("Dr7", C.c_uint64),
                ("Rax", C.c_uint64), ("Rcx", C.c_uint64), ("Rdx", C.c_uint64),
                ("Rbx", C.c_uint64), ("Rsp", C.c_uint64), ("Rbp", C.c_uint64),
                ("Rsi", C.c_uint64), ("Rdi", C.c_uint64), ("R8", C.c_uint64),
                ("R9", C.c_uint64), ("R10", C.c_uint64), ("R11", C.c_uint64),
                ("R12", C.c_uint64), ("R13", C.c_uint64), ("R14", C.c_uint64),
                ("R15", C.c_uint64), ("Rip", C.c_uint64),
                ("FltSave", C.c_byte * 512), ("VectorRegister", M128A * 26),
                ("VectorControl", C.c_uint64), ("DebugControl", C.c_uint64),
                ("LastBranchToRip", C.c_uint64), ("LastBranchFromRip", C.c_uint64),
                ("LastExceptionToRip", C.c_uint64), ("LastExceptionFromRip", C.c_uint64)]


class ADDRESS64(C.Structure):
    _fields_ = [("Offset", C.c_uint64), ("Segment", W.WORD), ("Mode", C.c_int)]


class KDHELP64(C.Structure):
    _fields_ = [("data", C.c_uint64 * 20)]


class STACKFRAME64(C.Structure):
    _fields_ = [("AddrPC", ADDRESS64), ("AddrReturn", ADDRESS64), ("AddrFrame", ADDRESS64),
                ("AddrStack", ADDRESS64), ("AddrBStore", ADDRESS64),
                ("FuncTableEntry", C.c_void_p), ("Params", C.c_uint64 * 4), ("Far", W.BOOL),
                ("Virtual", W.BOOL), ("Reserved", C.c_uint64 * 3), ("KdHelp", KDHELP64)]


class SYMBOL_INFO(C.Structure):
    _fields_ = [("SizeOfStruct", W.ULONG), ("TypeIndex", W.ULONG), ("Reserved", C.c_uint64 * 2),
                ("Index", W.ULONG), ("Size", W.ULONG), ("ModBase", C.c_uint64),
                ("Flags", W.ULONG), ("Value", C.c_uint64), ("Address", C.c_uint64),
                ("Register", W.ULONG), ("Scope", W.ULONG), ("Tag", W.ULONG),
                ("NameLen", W.ULONG), ("MaxNameLen", W.ULONG), ("Name", C.c_char * 1024)]


k32.OpenProcess.restype = W.HANDLE
k32.OpenThread.restype = W.HANDLE
k32.CreateToolhelp32Snapshot.restype = W.HANDLE
dbg.SymFunctionTableAccess64.restype = C.c_void_p
dbg.SymFunctionTableAccess64.argtypes = [W.HANDLE, C.c_uint64]
dbg.SymGetModuleBase64.restype = C.c_uint64
dbg.SymGetModuleBase64.argtypes = [W.HANDLE, C.c_uint64]
dbg.StackWalk64.argtypes = [W.DWORD, W.HANDLE, W.HANDLE, C.POINTER(STACKFRAME64), C.c_void_p,
                            C.c_void_p, C.c_void_p, C.c_void_p, C.c_void_p]
dbg.SymFromAddr.argtypes = [W.HANDLE, C.c_uint64, C.POINTER(C.c_uint64), C.POINTER(SYMBOL_INFO)]
dbg.SymInitialize.argtypes = [W.HANDLE, C.c_char_p, W.BOOL]

hp = k32.OpenProcess(PROCESS_ALL, False, pid)
dbg.SymSetOptions(0x2 | 0x10)  # UNDNAME | LOAD_LINES
if not dbg.SymInitialize(hp, sympath.encode(), True):
    print("SymInitialize failed", C.get_last_error())

snap = k32.CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)
te = THREADENTRY32()
te.dwSize = C.sizeof(te)
tids = []
ok = k32.Thread32First(snap, C.byref(te))
while ok:
    if te.th32OwnerProcessID == pid:
        tids.append(te.th32ThreadID)
    ok = k32.Thread32Next(snap, C.byref(te))

FTA = C.WINFUNCTYPE(C.c_void_p, W.HANDLE, C.c_uint64)(dbg.SymFunctionTableAccess64)
GMB = C.WINFUNCTYPE(C.c_uint64, W.HANDLE, C.c_uint64)(dbg.SymGetModuleBase64)

for tid in tids:
    ht = k32.OpenThread(THREAD_ALL, False, tid)
    k32.SuspendThread(ht)
    ctx_buf = C.create_string_buffer(C.sizeof(CONTEXT) + 16)
    addr = (C.addressof(ctx_buf) + 15) & ~15
    ctx = CONTEXT.from_address(addr)
    ctx.ContextFlags = 0x10000B  # CONTEXT_FULL (AMD64)
    if not k32.GetThreadContext(ht, C.c_void_p(addr)):
        print(f"thread {tid}: GetThreadContext failed {C.get_last_error()}")
        k32.ResumeThread(ht)
        continue
    sf = STACKFRAME64()
    sf.AddrPC.Offset, sf.AddrPC.Mode = ctx.Rip, 3
    sf.AddrFrame.Offset, sf.AddrFrame.Mode = ctx.Rbp, 3
    sf.AddrStack.Offset, sf.AddrStack.Mode = ctx.Rsp, 3
    print(f"=== thread {tid}")
    for _ in range(80):
        if not dbg.StackWalk64(0x8664, hp, ht, C.byref(sf), C.c_void_p(addr), None,
                               C.cast(FTA, C.c_void_p), C.cast(GMB, C.c_void_p), None):
            break
        pc = sf.AddrPC.Offset
        if not pc:
            break
        si = SYMBOL_INFO()
        si.SizeOfStruct = 88
        si.MaxNameLen = 1000
        disp = C.c_uint64()
        if dbg.SymFromAddr(hp, pc, C.byref(disp), C.byref(si)):
            print(f"  {si.Name.decode(errors='replace')}+{disp.value:#x}")
        else:
            print(f"  {pc:#x}")
    k32.ResumeThread(ht)
