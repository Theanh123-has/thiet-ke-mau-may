# Thiết kế mẫu may

**Phiên bản 0.4.4 · Thế Anh TCE · Windows 64-bit**

**[Tải bản 0.4.4 cho Windows 64-bit (.zip)](https://github.com/Theanh123-has/thiet-ke-mau-may/releases/download/v0.4.4/ThietKeMauMay-0.4.4-Windows-x64.zip)**

Giải nén gói ZIP rồi mở `ThietKeMauMay.exe`. Bạn có thể dùng ngay mà không cần cài đặt. Gói tải về có hướng dẫn tiếng Việt và một mẫu túi để tập nối điểm. Chương trình chưa có chữ ký số.

Mã nguồn được phát hành theo [giấy phép MIT](LICENSE). Bản quyền © 2026 Thế Anh TCE.

Ứng dụng tiếng Việt để vẽ mẫu, sắp xếp đường may, tạo mũi và mô phỏng trước khi xuất tệp. Lưu bản thiết kế gốc dưới dạng `.psdesign` để tiếp tục chỉnh sửa.

![Mẫu hoa sáu cánh với 8 đường và 462 mũi trong trình thiết kế](docs/hoa-sau-canh.png)

## Thử nối hai điểm trên bản vẽ

1. Nhấn **Ctrl+O** và mở `Noi-2-diem.psdesign` trong thư mục đã giải nén.
2. Bấm **Nối 2 điểm** bên trái hoặc nhấn **N**. Các đầu mút của đường hở sẽ hiện thành chấm tròn.
3. Bấm chấm tròn bên trái ở miệng túi. Đưa chuột tới chấm bên phải để xem trước đoạn nối dài 28 mm, rồi bấm để nối hai nửa túi.
4. Muốn khép đáy túi, bấm tiếp hai chấm tròn phía dưới. Bạn cũng có thể chọn hai đầu của bất kỳ đường hở nào để khép đường đó.

![Nút Nối 2 điểm ở cột trái và bốn đầu mút trên mẫu túi](docs/noi-2-diem.png)

**Chuột phải** để chọn lại điểm đầu, **Esc** để thoát và **Ctrl+Z** để hoàn tác. Lăn chuột để phóng to khi các chấm nằm sát nhau.

Nếu đường đã khép kín, hãy lưu một bản sao, dùng **Chọn** rồi bỏ dấu **Khép kín đường** trong bảng thuộc tính nếu có. Đường chạy không chỉ nối được với đường chạy không. Với mũi thủ công, bấm **Kiểm tra** để phát hiện bước mũi quá dài trước khi xuất.

## Tự biên dịch từ mã nguồn trên Windows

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

- The release executable is `target\release\ps300b-rebuilt.exe` (v0.4.4).
- 67 tests pass in the default suite. Two additional tests require local
  fixtures. All 69 passed on the development workstation, including 99
  machine profiles, five Brother EMB files, five valid SEW files, a SEW
  file correctly rejected for an invalid checksum, and a DXF with 89 splines.
- Run `ThietKeMauMay.exe Noi-2-diem.psdesign --join` from the extracted
  release folder to try the endpoint tool. Use `--demo` for the flower
  sample with 462 stitches.

## Portable single-file executable

Extract the Windows x64 ZIP from [Releases](https://github.com/Theanh123-has/thiet-ke-mau-may/releases)
and run `ThietKeMauMay.exe` on Windows 10 or 11. No installer or Rust
toolchain is needed. The executable is unsigned. The ZIP includes the
sample drawing, instructions, project license and third-party notices.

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
