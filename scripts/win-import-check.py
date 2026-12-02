#!/usr/bin/env python3
"""Windows PE 导入表体检：某个 exe/dll 一启动就挂、而且一个字输出都没有时，先用它。

典型症状（见 docs/dev/错误合集.md E-BUILD-10）：
    exit code 0xC0000139（STATUS_ENTRYPOINT_NOT_FOUND）——进程还没进 main 就死了，
    日志、stdout、弹框全都没有，所以只能从**导入表**下手。

两件事：
  dump    —— 列出 exe 导入了哪些 DLL、哪些函数（顺带看它到底有没有嵌清单）。
  resolve —— 在当前进程里对每条导入做 LoadLibrary + GetProcAddress，报出解析不到的那条。

为什么 resolve 有时会"假绿"：
    进程自己的清单会影响解析。比如 `comctl32!TaskDialogIndirect` 只有 comctl32 v6 才导出，
    而 python/pwsh 自己带清单、已经激活了 v6 —— 于是在它们里面查是通的，被测 exe 却挂。
    所以判据要两条一起看：① resolve 报的那个符号；② exe 里有没有
    `Microsoft.Windows.Common-Controls` 字符串（没有 = 没清单）。

用法（Windows，python 3.8+）：
    python scripts/win-import-check.py path\\to\\app.exe          # resolve
    python scripts/win-import-check.py path\\to\\app.exe dump     # 列全部导入

说明：只读，不改文件；不改 PATH、不装依赖。
"""

import ctypes
import struct
import sys

MANIFEST_MARKER = "Microsoft.Windows.Common-Controls"


def parse_imports(path):
    """返回 (PE32/PE32+, [(dll, [(kind, name), ...]), ...])。手写解析，不依赖 pefile。"""
    data = open(path, "rb").read()
    e_lfanew = struct.unpack_from("<I", data, 0x3C)[0]
    if data[e_lfanew : e_lfanew + 4] != b"PE\0\0":
        raise SystemExit("不是 PE 文件：%s" % path)
    coff = e_lfanew + 4
    nsec = struct.unpack_from("<H", data, coff + 2)[0]
    opt_size = struct.unpack_from("<H", data, coff + 16)[0]
    opt = coff + 20
    pe32plus = struct.unpack_from("<H", data, opt)[0] == 0x20B
    dd_off = opt + (112 if pe32plus else 96)
    imp_rva = struct.unpack_from("<I", data, dd_off + 8)[0]

    sections = []
    for i in range(nsec):
        s = opt + opt_size + i * 40
        vsize, vaddr, rsize, raddr = struct.unpack_from("<IIII", data, s + 8)
        sections.append((vaddr, max(vsize, rsize), raddr))

    def rva2off(rva):
        for vaddr, size, raddr in sections:
            if vaddr <= rva < vaddr + size:
                return raddr + (rva - vaddr)
        raise ValueError("bad RVA 0x%x" % rva)

    def cstr(rva, skip=0):
        off = rva2off(rva) + skip
        return data[off : data.index(b"\0", off)].decode(errors="replace")

    out, desc = [], rva2off(imp_rva)
    step, fmt, bit = (8, "<Q", 63) if pe32plus else (4, "<I", 31)
    while True:
        oft, _ts, _fwd, name_rva, ft = struct.unpack_from("<IIIII", data, desc)
        if name_rva == 0:
            break
        funcs, off = [], rva2off(oft or ft)
        while True:
            v = struct.unpack_from(fmt, data, off)[0]
            if v == 0:
                break
            if v & (1 << bit):
                funcs.append(("ord", str(v & 0xFFFF)))
            else:
                funcs.append(("name", cstr(v & 0x7FFFFFFF, skip=2)))  # IMAGE_IMPORT_BY_NAME: WORD hint
            off += step
        out.append((cstr(name_rva), funcs))
        desc += 20
    return ("PE32+" if pe32plus else "PE32"), out


def main():
    if len(sys.argv) < 2:
        raise SystemExit("用法: python scripts/win-import-check.py <exe> [dump]")
    path = sys.argv[1]
    mode = sys.argv[2] if len(sys.argv) > 2 else "resolve"
    kind, imports = parse_imports(path)
    blob = open(path, "rb").read().decode("utf-8", errors="ignore")
    has_manifest = MANIFEST_MARKER in blob

    print("%s: %d 个 DLL 导入" % (kind, len(imports)))
    print("内嵌清单（%s）: %s" % (MANIFEST_MARKER, "有" if has_manifest else "**没有**"))

    if mode == "dump":
        for dll, funcs in imports:
            print("%s (%d):" % (dll, len(funcs)))
            print("   " + ", ".join(f for k, f in funcs if k == "name"))
        return

    missing = []
    for dll, funcs in imports:
        try:
            handle = ctypes.WinDLL(dll)
        except OSError as e:
            missing.append((dll, "<DLL 加载失败: %s>" % e))
            continue
        for kind2, name in funcs:
            if kind2 != "name":
                continue
            try:
                getattr(handle, name)
            except AttributeError:
                missing.append((dll, name))

    if not missing:
        print("全部导入都解析得到（注意上文说的'假绿'）")
    else:
        print("解析不到 %d 条：" % len(missing))
        for dll, name in missing:
            print("  %s!%s" % (dll, name))
    if missing and not has_manifest:
        print("\n→ 组合起来就是 0xC0000139 的典型形态：缺清单 + 用到只有 v6 才有的导出。")
        print("  修法见 docs/dev/错误合集.md E-BUILD-10（把清单链接到每个产物）。")


main()
