# Học tiếng Trung HSK 1

Trang web học 315 từ HSK 1 (3.0) cho người Việt, chia theo 15 bài, có âm Hán Việt, câu ví dụ, flashcard ôn giãn cách, tập viết theo thứ tự nét và quiz. Giao diện dùng tranh cuộn *Thiên Lý Giang Sơn đồ*: nhớ thêm từ thì tranh hiện thêm màu.

Viết bằng Rust, chạy trên trình duyệt bằng WebAssembly. Không dùng framework hay SDK: phần đăng nhập và đồng bộ gọi thẳng REST của Google.

## Cấu trúc

- `crates/core`: từ vựng (`words.txt`), lịch ôn, gộp tiến trình, chấm nét chữ. Có kiểm thử.
- `crates/web`: giao diện, đăng nhập, đồng bộ.
- `xtask`: công cụ dựng trang.
- `web`: HTML, CSS, tranh, phông, nét chữ.
- `docs`: bản đã dựng, GitHub Pages đọc từ đây. Đừng sửa tay.

## Chạy

Cần Rust và đích WebAssembly:

```
rustup target add wasm32-unknown-unknown
cargo test
cargo xtask build
cargo xtask serve
```

rồi mở http://localhost:5178. Đặt biến `WASM_OPT` trỏ tới công cụ `wasm-opt` của Binaryen nếu muốn gói nhỏ hơn. Trên Windows, nếu báo lỗi đường dẫn quá dài, đặt `CARGO_TARGET_DIR` tới một thư mục ngắn.

## Đăng nhập Google

Cấu hình nằm ở `crates/web/src/config.rs` (được phép công khai), quy tắc bảo mật ở `firestore.rules`. Nếu đổi tên miền trang, cần thêm địa chỉ mới ở hai nơi:

1. Google Cloud > Google Auth Platform > Clients > Authorized redirect URIs (địa chỉ đầy đủ, có dấu `/` cuối).
2. Firebase > Authentication > Settings > Authorized domains.

Đăng nhập được giữ cho tới khi bấm Đăng xuất hoặc xóa dữ liệu trình duyệt. Tiến trình trên tài khoản vẫn còn khi đăng nhập lại.

## Nguồn

- Tranh: Vương Hy Mạnh, *Thiên Lý Giang Sơn đồ* (1113), Bảo tàng Cố Cung, qua Wikimedia Commons, phạm vi công cộng.
- Nét chữ: [Hanzi Writer](https://hanziwriter.org) (MIT) là nguồn của cách chấm nét; dữ liệu từ Make Me a Hanzi (Arphic Public License, xem `web/strokes/ARPHICPL.txt`).
- Phông: Alegreya, Alegreya Sans, LXGW WenKai (SIL OFL, xem `web/fonts/`).
- Danh sách từ và cách chia bài theo giáo trình HSK 1 (3.0). Nghĩa tiếng Việt và câu ví dụ được soạn riêng, không chép từ sách.
