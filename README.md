# Học tiếng Tung Quổ Rẩn HSK 1, 2, 3

Trang web dẫn người Việt học theo bộ sách *New HSK Course* (HSK 3.0), 48 bài. Mỗi bài đi đúng trình tự trong sách: khởi động, từ mới, các bài khóa (nghe hai lần, chọn đáp án, đọc, phân vai), ngữ pháp, luyện tập tổng hợp, viết chữ, sách bài tập, rồi bài chấm điểm. Đạt 60% mới mở bài sau. Có lịch hạn cho từng bài, báo trễ, nhắc trên trình duyệt và xuất lịch cho điện thoại.

## Sách và âm thanh gốc

Trang **không chứa** nội dung sách. Người dùng tự gắn sách của mình bằng file `.hskbook`; file nằm trong trình duyệt của họ. Chủ trang cũng có thể để sách của mình trong kho riêng trên Firestore, chỉ những tài khoản Google ghi trong `config/members` (sửa ở bảng điều khiển Firebase) mới mở được; quy tắc nằm trong `firestore.rules`. Không đưa file `.hskbook`, PDF hay MP3 của sách vào kho này.

Định dạng: dòng `HSKBOOK1`, dòng số byte của chỉ mục, chỉ mục (`tên vị-trí độ-dài` mỗi dòng), rồi dữ liệu. Tên: `s12` là trang 12 sách học, `b12` là trang 12 sách bài tập (ảnh WebP), `t3-1` và `w3-1` là bài nghe 3-1 của hai sách, `mock` là bài nghe đề thi thử (MP3).

Từ vựng, nghĩa, câu ví dụ, giải thích ngữ pháp, hội thoại luyện thêm và câu hỏi trên trang được soạn riêng. Âm thanh trong `web/audio` do máy đọc (Kokoro v1.1, Apache 2.0).

Viết bằng Rust, chạy trên trình duyệt bằng WebAssembly. Không dùng framework hay SDK: phần đăng nhập và đồng bộ gọi thẳng REST của Google.

## Cấu trúc

- `crates/core`: từ vựng (`words.txt`), hội thoại và ngữ pháp (`course.txt`, `grammar.txt`), số trang sách (`pages.txt`), bộ ra đề, lịch hạn, lịch ôn, gộp tiến trình, chấm nét chữ. Có kiểm thử.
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
- Nghĩa của từ ngoài danh sách khóa (`crates/core/more.txt`): rút gọn và chỉnh lại từ [CVDICT](https://github.com/ph0ngp/CVDICT) của Phong Phan, CC BY-SA 4.0; tệp đó cũng theo giấy phép này.
- Danh sách từ, tên điểm ngữ pháp và số trang theo bộ New HSK Course 1, 2, 3.

## Lão Gà Khô

`crates/teacher` là máy chủ nhỏ viết bằng Rust, chạy trên Cloudflare Workers (gói miễn phí). Mỗi giờ nó xem tiến trình của từng người, nhắn qua Zalo Bot khi tới giờ học hoặc trễ hạn, giao bài theo từ hay sai, và trả lời câu hỏi bằng Gemini. Hết lượt AI thì dùng lời nhắn soạn sẵn trong `crates/core/src/teacher.rs`.

Chỉ người mở được kho sách mới dùng được. Tên và email không được lưu ở đây và không gửi cho AI. Ba khóa `ZALO_TOKEN`, `ZALO_SECRET`, `GEMINI_KEY` nằm trong phần bí mật của Cloudflare, không có trong repo.
