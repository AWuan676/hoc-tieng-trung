# Design

Thế giới hình ảnh: tranh cuộn thanh lục *Thiên Lý Giang Sơn đồ*. Mỗi quyển là một lần đi hết bức tranh; màu hiện và sương tan theo số bước đã xong.

- **Trang chủ** chiếm trọn màn hình: tranh cuộn ngang có quán tính, mỗi bài là một bức trướng treo, bản đồ thu nhỏ ở đáy.
- **Trang bài và tra từ**: lưới ô chữ, chi tiết từ ở cột bên (điện thoại: tấm trượt từ dưới lên).
- **Mặt bàn** (trang bài, từng bước, đề thi): cả bài trải thành dải sách xếp 经折装, sách học hàng trên, sách bài tập hàng dưới. Người học đưa ống kính trên dải: lùi ra thấy cả bài, chúi vào thì đọc. Không có chế độ phóng to riêng, không có nút lật trang bắt buộc. Nhãn bước dán ngay trên trang của nó; đổi bước thì ống kính bay tới. Việc phải làm nằm ở mảnh giấy bên cạnh, gập lại được.
- **Nghe ngay trên trang**: nút loa nằm đúng biểu tượng loa in trong sách. Chạm một dòng thì băng gốc đọc đúng dòng đó; dòng đang đọc sáng lên, từ của dòng hiện dưới kèm nghĩa.
- **Bút dạ**: tô đoạn không hiểu để xem nghĩa từng từ hoặc hỏi trợ lý.
- **Viết vở**: việc làm trên giấy, web giao và đối chiếu; có phiếu ô chữ để in.
- **Thẻ, quiz**: chế độ tập trung trên nền thạch thanh. Thẻ lật thật, vuốt trái phải để trả lời.
- Nền là giấy tuyên `#f5f0e4`, thẻ `#fffcf4`. Màu mạnh nằm ở đầu trang, dải bài và nét chữ, không rải vụn.
- Năm sắc khoáng (`data-pig` 0 tới 4): thạch lục `#17705a`, thạch thanh `#1f5c9c`, son `#b03a24`, đất son `#96561a`, yên chi `#8c3158`. Mỗi bài giữ một sắc ở mọi nơi; mỗi mục trên thanh đầu cũng có sắc riêng. Vàng đất `#e2b45a` là hành động chính trên nền màu, thạch lục là hành động chính trên nền giấy.
- Màu chữ Hán mang nghĩa: thanh 1 đỏ, thanh 2 lục, thanh 3 lam, thanh 4 tím, thanh nhẹ xám. Luôn đi kèm pinyin, không dùng màu thay cho chữ.
- Tranh dùng khúc thật, tăng nhẹ độ tươi, nhuộm sắc của trang từ trái sang.
- Chữ: Alegreya cho tiêu đề, Alegreya Sans cho nội dung, LXGW WenKai (khải thư) cho chữ Hán.
- Vạch dưới ô chữ là mức nhớ 1 tới 5, không phải trang trí.
- Chuyển động: ống kính là lò xo tới hạn, nhận vận tốc của tay, chụp lại được giữa chừng; kéo quá mép thì nặng dần. Phần còn lại giảm tốc kiểu lũy thừa. Tôn trọng `prefers-reduced-motion`.
