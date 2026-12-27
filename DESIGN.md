# Design

Thế giới hình ảnh: tranh cuộn thanh lục *Thiên Lý Giang Sơn đồ*. Mỗi quyển là một lần đi hết bức tranh; màu hiện và sương tan theo số bước đã xong.

- **Trang chủ** chiếm trọn màn hình: tranh cuộn ngang có quán tính, mỗi bài là một bức trướng treo, bản đồ thu nhỏ ở đáy.
- **Trang bài và tra từ**: lưới ô chữ, chi tiết từ ở cột bên (điện thoại: tấm trượt từ dưới lên).
- **Bàn học**: trang sách bên trái, việc phải làm bên phải, nút “Xong bước này” luôn ở đáy và nói rõ còn thiếu gì. Trễ hạn dùng màu son.
- **Trang sách**: bấm từ ra thẻ, bút dạ vàng để tô đoạn cần hỏi, phóng to kín màn hình.
- **Viết vở**: việc làm trên giấy, web giao và đối chiếu; có phiếu ô chữ để in.
- **Thẻ, quiz**: chế độ tập trung trên nền thạch thanh. Thẻ lật thật, vuốt trái phải để trả lời.
- Nền là giấy tuyên `#f5f0e4`, thẻ `#fffcf4`. Màu mạnh nằm ở đầu trang, dải bài và nét chữ, không rải vụn.
- Năm sắc khoáng (`data-pig` 0 tới 4): thạch lục `#17705a`, thạch thanh `#1f5c9c`, son `#b03a24`, đất son `#96561a`, yên chi `#8c3158`. Mỗi bài giữ một sắc ở mọi nơi; mỗi mục trên thanh đầu cũng có sắc riêng. Vàng đất `#e2b45a` là hành động chính trên nền màu, thạch lục là hành động chính trên nền giấy.
- Màu chữ Hán mang nghĩa: thanh 1 đỏ, thanh 2 lục, thanh 3 lam, thanh 4 tím, thanh nhẹ xám. Luôn đi kèm pinyin, không dùng màu thay cho chữ.
- Tranh dùng khúc thật, tăng nhẹ độ tươi, nhuộm sắc của trang từ trái sang.
- Chữ: Alegreya cho tiêu đề, Alegreya Sans cho nội dung, LXGW WenKai (khải thư) cho chữ Hán.
- Vạch dưới ô chữ là mức nhớ 1 tới 5, không phải trang trí.
- Chuyển động: giảm tốc kiểu lũy thừa, tôn trọng `prefers-reduced-motion`.
