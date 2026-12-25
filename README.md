# Thiết kế mẫu may

**Phiên bản 0.4.3 · Thế Anh TCE · Windows 64-bit**

Mã nguồn được phát hành theo [giấy phép MIT](LICENSE). Bản quyền © 2026 Thế Anh TCE.

Ứng dụng tiếng Việt để vẽ mẫu, sắp xếp đường may, tạo mũi và mô phỏng trước khi xuất tệp. Lưu bản thiết kế gốc dưới dạng `.psdesign` để tiếp tục chỉnh sửa.

![Mẫu hoa sáu cánh với 8 đường và 462 mũi trong trình thiết kế](docs/hoa-sau-canh.png)

## Chạy trên Windows

1. Mở thư mục chứa `Cargo.toml`. Nếu máy chưa có Rust, chạy `.\build.cmd -Setup` một lần để tải bộ công cụ và biên dịch. Nếu đã có Rust, chạy `.\build.cmd`.
2. Mở `open.cmd` hoặc chạy `.\target\release\ps300b-rebuilt.exe --demo` để xem mẫu hoa.
3. Khi sửa mã nguồn, chạy lại `.\build.cmd` trước khi mở bản mới. Dùng `.\build.cmd -Test` để kiểm thử.

Xem [sổ tiến độ chung](TIEN_DO.md) để tiếp tục công việc. Dữ liệu máy và mẫu may cá nhân được lưu riêng. Chức năng xuất EMB và SEW đang thử nghiệm phần hình học và chưa được kiểm chứng trên máy may thật.

## Project overview

This is an independently built desktop pattern editor (clean-room rebuild
based on the observed behaviour of PS-300B 2.66). It opens directly
without an activation prompt; it never loads Brother code, and it does
not patch or bypass the original program's authentication.

## Current build status (2026-12-25)

- Release build works: `target\release\ps300b-rebuilt.exe` (v0.4.3).
- 57 tests pass in the default suite. Two additional tests require local
  fixtures. All 59 passed on the development workstation, including 99
  machine profiles, five Brother EMB files, five valid SEW files, a SEW
  file correctly rejected for an invalid checksum, and a DXF with 89 splines.
- Launched with `--demo`; the editor window opens directly (462 stitches
  in the sample), with no key prompt.

## Portable single-file executable

Copy `ThietKeMauMay.exe` (built to `D:\PS300B-Rebuilt\` by the project
owner, or `target\release\ps300b-rebuilt.exe` after a local build) to
any Windows 10/11 64-bit machine and run it directly. It needs no
installer, no Rust/Cargo, and no extra DLLs — only the Windows system
libraries every Windows install already has. The executable is not
code-signed, so Windows SmartScreen may warn on first run on a new
machine ("More info → Run anyway").

## Build the application

Double-click `open.cmd` to open the existing release or build it if it is
missing. After source changes, use `build.cmd` first to rebuild the editor.

Open the `app` folder in File Explorer and open a terminal there. The
build uses files inside this folder; it does not require changing the
computer's permanent PATH.

1. Run `build.cmd` to use Cargo from PATH, `CARGO_HOME`, your user
   profile's `.cargo` folder, or the isolated compiler in
   `../.studio-tools` if present. The default is a release build.
2. If no compiler is available, run `build.cmd -Setup`. This downloads
   the official Rust toolchain into `../.studio-tools`, checks the
   published checksum, then builds. Internet access is required.
3. After a successful build, open `target\release\ps300b-rebuilt.exe`.

`build.cmd -Test` runs the default suite. The optional interchange test
requires `../checks/interop`, installed machine profiles and external
SEW samples. `SEW_FIXTURE_DIR` can override the SeamCraft sample folder.
`PATTERN_FIXTURE_DIR` defaults to the Windows desktop and holds
`ISMS0100.SEW` and `New folder (10)/Untitled-1.dxf` for the two optional
tests. Use `cargo test --locked -- --include-ignored` when Cargo and all
fixtures are available.

## Use the editor

Use **File** to create, open, merge, save, or close a drawing, and to
read the machine/frame settings (Ctrl+M) or the design information.
Save your working document as `.psdesign`; reopen it to continue
editing. Preview the page with **File → Xem trước khi in…** and export
a 150 dpi PNG of the A4 page (fit or true size, portrait/landscape).

Openable inputs: DXF outlines including SPLINE curves (open, closed
and periodic B-splines are sampled to points), Tajima DST/DSB/DSZ stitches, Brother EMB
geometry, Wilcom EMB reference images, industrial SEW (read-only
inspector; geometry can be copied into the drawing), and Brother ROM
`.bin`/`.rom` files (information only). PNG/JPEG/BMP/GIF can be placed
as a reference image. Use the drawing tools and the property panel to
edit the pattern, and **Undo**/**Redo** to revise changes.

Exports: DXF, Tajima DST, coordinate CSV, Brother EMB (geometry trial,
self-checked by reading it back), industrial SEW/BIL (geometry trial,
self-checked by parsing it back), and **Ghi ra phương tiện máy…**,
which writes a SEW file into a folder you pick (USB/card/drive) named
from the machine profile template, e.g. `ISMS0200.SEW`, never
overwriting an existing file.

## Compatibility and scope

Implemented and tested against local fixtures: document editing,
stitch/feed/code editing, DXF exchange, DST exchange, Brother EMB
geometry read/write, industrial SEW read (inspector) and write,
machine PRM catalog (99 profiles from the installed 2.66 table),
media-folder SEW naming, ROM `.bin`/`.ROM` information reading, print
preview and PNG export.

Not implemented:

- Serial/floppy transfer protocols to a real machine and EPROM/ROM-card
  writing to hardware. The `.bin` pattern-table payload encoding is not
  fully decoded, so no EPROM image is written (only the 86-byte `.ROM`
  descriptor layout is generated in code).
- Direct printer-driver output; printing is preview + PNG export.
- Exact original stitch-generation parity (pitch distribution, tack,
  underlay and border formulas) is approximated and not verified
  against the original generator.
- EMB/SEW exports are geometry trials: they are not verified on a real
  Brother/Supreme controller. Always keep the `.psdesign` source and
  test-read exported files on the target machine first.
