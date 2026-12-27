# Học tiếng Trung HSK 1

Trang web học 315 từ HSK 1 (3.0) cho người Việt, chia theo 15 bài, có âm Hán Việt, câu ví dụ, flashcard ôn giãn cách, tập viết theo thứ tự nét và quiz. Giao diện dùng tranh cuộn *Thiên Lý Giang Sơn đồ*: nhớ thêm từ thì tranh hiện thêm màu.

Trang tĩnh, không cần cài đặt. Chạy trên máy:

```
python -m http.server 5178
```

rồi mở http://localhost:5178.

## Bật đăng nhập Google

Khi chưa bật, tiến trình vẫn lưu trên trình duyệt. Để đồng bộ giữa các máy:

1. Vào https://console.firebase.google.com, bấm tạo dự án (gói Spark miễn phí).
2. **Authentication** > Get started > Sign-in method > bật **Google**.
3. **Authentication** > Settings > Authorized domains > thêm tên miền trang web (ví dụ `awuan676.github.io`).
4. **Firestore Database** > Create database > chọn Production mode.
5. Trong Firestore, mở thẻ **Rules**, dán nội dung file `firestore.rules`, bấm Publish.
6. **Project settings** > Your apps > thêm ứng dụng Web, chép đoạn `firebaseConfig` vào `js/firebase-config.js`.

Đăng nhập được giữ cho tới khi bấm Đăng xuất hoặc xóa dữ liệu trình duyệt. Tiến trình trên tài khoản vẫn còn khi đăng nhập lại.

## Sửa từ vựng

Sửa `tools/words.txt`, rồi chạy `tools/build.py` để tạo lại `js/words.js`, dữ liệu nét và phông chữ. Kiểm thử phần lưu tiến trình: `node --test tests/`.

## Nguồn

- Tranh: Vương Hy Mạnh, *Thiên Lý Giang Sơn đồ* (1113), Bảo tàng Cố Cung, qua Wikimedia Commons, phạm vi công cộng.
- Nét chữ: [Hanzi Writer](https://hanziwriter.org) (MIT), dữ liệu từ Make Me a Hanzi (Arphic Public License, xem `strokes/ARPHICPL.txt`).
- Phông: Alegreya, Alegreya Sans, LXGW WenKai (SIL OFL, xem `fonts/`).
- Danh sách từ và cách chia bài theo giáo trình HSK 1 (3.0). Nghĩa tiếng Việt và câu ví dụ được soạn riêng, không chép từ sách.
