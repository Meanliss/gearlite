import subprocess, sys, os, shlex, tempfile

user_home = os.path.expanduser("~")
base = os.path.join(user_home, ".rustup", "toolchains", "stable-x86_64-pc-windows-gnu", "lib", "rustlib")
lld = os.path.join(base, "x86_64-pc-windows-gnu", "bin", "gcc-ld", "ld.lld.exe")
sc_lib = os.path.join(base, "x86_64-pc-windows-gnullvm", "lib", "self-contained")
gnu_sc_lib = os.path.join(base, "x86_64-pc-windows-gnu", "lib", "self-contained")

def find_win_sdk_um():
    kits_root = r"C:\Program Files (x86)\Windows Kits\10\Lib"
    if os.path.isdir(kits_root):
        versions = []
        for name in os.listdir(kits_root):
            candidate = os.path.join(kits_root, name, "um", "x64")
            if os.path.isdir(candidate):
                parts = tuple(int(p) for p in name.split(".") if p.isdigit())
                versions.append((parts, candidate))
        if versions:
            versions.sort()
            return versions[-1][1]
    return r"C:\Program Files (x86)\Windows Kits\10\Lib\10.0.26100.0\um\x64"

win_sdk_um = find_win_sdk_um()

def expand_args(argv):
    out = []
    for a in argv:
        if a.startswith("@") and os.path.isfile(a[1:]):
            with open(a[1:], "r", encoding="utf-8", errors="ignore") as f:
                raw = f.read()
            parts = shlex.split(raw, posix=False)
            for p in parts:
                if len(p) >= 2 and p[0] == '"' and p[-1] == '"':
                    p = p[1:-1]
                out.append(p)
        else:
            out.append(a)
    return out

raw_args = expand_args(sys.argv[1:])
lld_args = [
    "-m", "i386pep",
    "-Bdynamic",
    os.path.join(sc_lib, "crt2.o"),
    "-L", sc_lib,
    "-L", win_sdk_um,
    "-L", gnu_sc_lib,
]

skip = {"-nolibc", "--unwindlib=libunwind", "-static-libgcc", "-m64", "-nodefaultlibs"}
for a in raw_args:
    if a in skip:
        continue
    if a.startswith("-Wl,"):
        lld_args.extend(a[4:].split(","))
    else:
        lld_args.append(a)

lld_args.extend(["-lunwind", "-lmingw32", "-lmingwex", "-lmsvcrt", "-lkernel32", "-luser32", "-lshell32", "-ladvapi32", "-lgdi32", "-lole32"])

# Debug builds pass hundreds of object files; putting them all on the command line
# overflows Windows' 32K limit (WinError 206). Hand them to lld in a response file.
# "-m i386pep" stays on the real command line so lld picks its MinGW driver.
rsp = tempfile.NamedTemporaryFile("w", suffix=".rsp", delete=False, encoding="utf-8")
try:
    with rsp:
        rsp.write(subprocess.list2cmdline(lld_args[2:]))
    res = subprocess.run([lld, "-m", "i386pep", "@" + rsp.name])
finally:
    os.unlink(rsp.name)
sys.exit(res.returncode)
