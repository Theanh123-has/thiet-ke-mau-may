# Thiết kế mẫu may · Sổ tiến độ chung

**Ngày 25/12/2026 · Phiên bản 0.4.4 · Thế Anh TCE**

Codex và OpenCode dùng chung tệp này. Khi chuyển công cụ, đọc mốc mới nhất và đối chiếu phiên bản trong `Cargo.toml`. Trước khi sửa, ghi phần đang làm để tránh hai bên cùng sửa một tệp. Khi xong, ghi kết quả và phần còn lại. Sổ được cập nhật thủ công, không sao chép nội dung trò chuyện.

## Nơi làm việc

| Nội dung | Đường dẫn |
| --- | --- |
| Mã nguồn của dự án Craft Anything | Thư mục chứa [Cargo.toml](Cargo.toml), thường ở `%USERPROFILE%\Documents\Craft Anything\ps300b221up\app` |
| Tệp chạy từ lối tắt **Thiết kế mẫu may** | `D:\PS300B-Rebuilt\ThietKeMauMay.exe` |
| Gói mang sang máy khác | `D:\PS300B-Rebuilt\ThietKeMauMay.zip` |
| Kết quả kiểm thử trên máy phát triển | `../checks/join-044/tests.log` và `../checks/join-044/release-portable.log` |

Đây là trình thiết kế mẫu độc lập. Thư mục `D:\ps300b` chứa phần mềm Brother PS-300B 2.66 của hãng, tách riêng với mã nguồn trên.

## Mốc đã xác nhận

- **23/12 · Codex · 0.3.0** — Hoàn thiện bản chạy giao diện tiếng Việt, chỉnh sửa và mô phỏng mũi, đọc khung máy, trao đổi DXF và DST, xem dữ liệu EMB và SEW. Bộ công cụ biên dịch nằm ở `../.studio-tools`. Các ghi chú cũ về thiếu Cargo đã hết hiệu lực trên máy này.
- **24–25/12 · OpenCode · đến 0.4.3** — Thêm xem trước trang A4, xuất PNG, đọc thông tin ROM và ghi tệp SEW theo số thứ tự. Đổi tên và biểu tượng ứng dụng, đóng gói bản chạy độc lập. Bản 0.4.2 đọc đường cong SPLINE. Bản 0.4.3 có **Nối với đường gần nhất** và **Khép đầu và cuối đường này**, hỗ trợ hoàn tác.
- **25/12 · Codex · đối chiếu 0.4.3** — 57 bài kiểm thử thường và 2 bài dùng dữ liệu trên máy đều đạt. Tệp `Untitled-1.dxf` có 89 đường cong, 5.820 điểm, kích thước 194,73 × 207,96 mm. Đọc được 99 cấu hình máy, 5 mẫu Brother EMB và 5 mẫu SEW hợp lệ. Chương trình từ chối đúng mẫu SEW có tổng kiểm tra sai.
- **Đối chiếu gói phát hành** — Tệp chạy trong ZIP khớp từng byte với `ThietKeMauMay.exe` trên ổ D và bản trong `target\release`. Không thay thế các tệp phát hành hoặc lối tắt.
- **25/12 · Chạy thử từ ổ D** — [Mẫu hoa sáu cánh](docs/hoa-sau-canh.png) hiển thị 8 đường và 462 mũi. Mô phỏng đã chạy đến mũi thứ 5 ở thời điểm chụp. Mẫu ông già Noel có 89 đường và chưa tạo mũi. Hai ảnh kiểm tra nằm trên máy ở `../checks/studio-043-play.png` và `../checks/studio-043-dxf.png`. Tệp DXF gốc giữ nguyên.
- **25/12 · Codex · chuẩn bị kho Git** — Mã nguồn, biểu tượng, hướng dẫn và sổ này nằm ở nhánh `main`. Đã bỏ tên tài khoản Windows cố định khỏi hai bài kiểm thử dùng tệp mẫu và chạy lại đủ 59 bài thành công. Tệp mẫu cá nhân, bộ cài, dữ liệu máy và thư mục phân tích được giữ riêng.
- **25/12 · Codex · mã nguồn mở 0.4.3** — [Kho GitHub](https://github.com/Theanh123-has/thiet-ke-mau-may) đã công khai. Thay tệp trống bằng [giấy phép MIT](LICENSE) của Thế Anh TCE, thêm liên kết trong `README.md` và khai báo giấy phép trong `Cargo.toml`. Cả 59 bài kiểm thử đều đạt. Lần sau, đối chiếu nhánh `main` trên GitHub trước khi chỉnh sửa.

## Lưu ý khi làm tiếp mẫu ông già Noel

Mẫu cao 207,96 mm, vượt chiều cao khung mặc định 300 × 200 mm. Nếu cần giữ nguyên kích thước, chọn khung thực tế đủ lớn. Nếu chấp nhận giảm kích thước, trên bản sao hãy chọn **Biến đổi → Thu nhỏ vừa khung, chừa lề 2 mm** khi cả 89 đường đều hiện. Kích thước dự kiến sau khi thu là khoảng 183,53 × 196 mm. Sau đó chọn **Tạo mũi cho các đường hiện** và **Kiểm tra**. Chưa áp dụng các thay đổi này vào mẫu của người dùng.

## Việc còn mở

1. Khi nối hai đầu mút ở xa nhau trên đường có mũi thủ công, kiểm tra bước may dài bằng nút **Kiểm tra**. Thử với bản sao mẫu trước khi quyết định có cần chia nhỏ đoạn nối.
2. DXF dạng khối INSERT và vùng HATCH chưa được hỗ trợ. Cần mẫu có kết quả đối chiếu nếu bổ sung hai loại này.
3. Xuất Brother EMB và SEW mới thử nghiệm phần hình học. Chưa xác nhận đầy đủ mã điều khiển, khả năng đọc lại bằng phần mềm hãng hoặc trên máy may thật. Phần ROM chỉ đọc thông tin. Chưa thử truyền dữ liệu tới thiết bị.
4. Kiểm tra định dạng mã nguồn bằng `cargo fmt --check` còn báo khác biệt ở `src/formats.rs`. Chưa định dạng lại mã của OpenCode.

## 25/12 · Codex · 0.4.4 · Nối 2 điểm

- **Nối 2 điểm** nằm bên trái, trong trình đơn **Vẽ** và bảng **Biến đổi**. Nhấn **N**, chọn lần lượt hai đầu mút. Xem trước chiều dài, bấm chuột phải để chọn lại, **Esc** để thoát, **Ctrl+Z** để hoàn tác. Vẫn có thể dùng **Nối với đường gần nhất**.
- Phần chọn đầu mút và ghép đường nằm ở `src/join.rs` và `src/workbench.rs`. Giao diện, phím tắt và trợ giúp nằm ở `src/main.rs`, `src/panels.rs` và `src/windows.rs`. Đã cập nhật phiên bản trong `Cargo.toml` và `Cargo.lock`.
- Đã thêm 10 bài kiểm thử ở `src/join/tests.rs`. Cả 67 bài thường và 2 bài dùng dữ liệu cục bộ đều đạt. Thao tác mô phỏng trên giao diện nối đúng hai đầu miệng túi cách 28 mm, giữ nguyên khe đáy 8 mm. Đã kiểm tra hoàn tác, làm lại, lưu và mở lại.
- Đã cập nhật hai tệp chạy và gói ZIP ở `D:\PS300B-Rebuilt`. Mở được [mẫu túi](docs/noi-2-diem.png) từ bản giải nén. Gói `ThietKeMauMay-0.4.4-Windows-x64.zip` có chương trình, mẫu thử tự tạo, hướng dẫn và các giấy phép. Bản cũ được giữ riêng trên máy. Không đưa mẫu cá nhân hay dữ liệu máy vào gói.
- Mẫu ông già Noel có 89 đường đã kín. Muốn nối lại cần mở đường trên bản sao. Chưa thay đổi tệp gốc và chưa thử trên máy may thật.

## Lần làm việc tiếp theo

Ghi ngày, công cụ, phiên bản, phần đang làm, tệp đã sửa, kết quả thử và việc tiếp theo. Đọc lại cuối sổ ngay trước khi lưu để giữ các cập nhật của bên kia.
