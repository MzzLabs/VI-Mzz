import hashlib
import re
import subprocess
import sys
from pathlib import Path

exe = Path(sys.argv[1])
data = exe.read_bytes()
for needle in {"/home/", "/root/", str(Path.home())}:
    for codec in ("ascii", "utf-16le"):
        if needle.encode(codec) in data:
            sys.exit(f"build path leaked: {needle} ({codec})")


def read(*args):
    return subprocess.check_output([*args, exe], text=True)


imports = read("llvm-readobj", "--coff-imports")
static = re.findall(r"^Import \{\s+Name: (\S+)", imports, re.M)
delayed = re.findall(r"^DelayImport \{\s+Name: (\S+)", imports, re.M)
if not static or not {"d3d12.dll", "dxgi.dll", "xinput1_4.dll"} <= set(delayed):
    sys.exit("unexpected PE import table")
for dll in static:
    if dll.lower().startswith(("d3d", "d2d", "dxgi", "dxcore", "xinput", "dcomp", "opengl", "vulkan")):
        sys.exit("static graphics import: " + dll)

disasm = read("llvm-objdump", "-d")
count = len(re.findall(r"^[0-9a-f]+: [0-9a-f]{2} ", disasm, re.M))
if count < 1000000:
    sys.exit("incomplete LLVM disassembly")
addresses = [int(a, 16) for a in re.findall(r"^([0-9a-f]+):\s+62 ", disasm, re.M)]
if addresses:
    start = addresses[0] - 0x1e4
    end = start + 0x57b
    code = read("llvm-objdump", "-d", f"--start-address={start}", f"--stop-address={end}")
    block = bytearray()
    for line in code.splitlines():
        match = re.match(r"^[0-9a-f]+: ((?:[0-9a-f]{2} )+)", line)
        if match:
            insn = bytearray.fromhex(match[1])
            if "(%rip)" in line:
                offset = 5 if "vpclmul" in line else 4
                insn[len(insn)-offset:len(insn)-offset+4] = bytes(4)
            block.extend(insn)
    digest = hashlib.sha256(block).hexdigest()
    approved_crc_04fe39ac = "9d1674bad67a03b3552e04b1a59eaf0638373e05acb3447bad8d93a72e832b3e"
    if (len(addresses) != 26 or addresses[-1] >= end or len(block) != end - start
            or digest != approved_crc_04fe39ac):
        sys.exit(f"unrecognized EVEX instructions: {len(addresses)}, {len(block)} bytes, {digest}")

print("sha256:", hashlib.sha256(data).hexdigest())
print("bytes:", len(data))
print("total_insns:", count)
print("build_host_path_leaks: 0")
print("static_graphics_imports: 0")
print("delay_imports:", ", ".join(delayed))
print("runtime_dispatched_crc_evex:", len(addresses))
print("unconditional_evex: 0")
