//! Ngăn Hanzii: mở nguyên trang tra từ hoặc trang dịch của hanzii.net ngay trong web. Không lấy dữ liệu của họ ra ngoài.
use crate::{dom::*, view::icon};

/// Nút tra một từ hay cả câu; Hanzii dịch câu rồi tách từng từ.
pub fn button(text: &str, label: &str) -> String { format!(r#"<button class="btn" data-act="hanzii" data-arg="{}">{label}</button>"#, escape(text)) }
const FRAME: &str = r#"sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-popups-to-escape-sandbox allow-modals" allow="microphone; autoplay; clipboard-write" referrerpolicy="strict-origin-when-cross-origin""#;
/// Mục Tra từ: nguyên trang dịch của Hanzii, chiếm hết phần dưới thanh đầu trang.
pub fn page(word: &str) -> String {
    let url = if word.is_empty() { "https://hanzii.net/translate?hl=vi".to_string() } else { format!("https://hanzii.net/search/word/{}?hl=vi", encode(&word.replace(['/', '?', '#'], " "))) };
    format!(r#"<section class="hz-trang"><h1 class="an">Tra từ trên Hanzii</h1><p class="hz-cho" role="status">Đang mở Hanzii</p><iframe src="{url}" title="Từ điển Hanzii" {FRAME}></iframe></section>"#)
}
pub fn is_open() -> bool { q("#hanzii.open").is_some() }
/// Mở ngăn. Chuỗi rỗng thì mở trang dịch, để dán câu dài hoặc dịch từ tiếng Việt sang.
pub fn open(text: &str) {
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
    // Dấu gạch chéo làm hỏng đường dẫn của họ.
    let url = if text.is_empty() { "https://hanzii.net/translate?hl=vi".to_string() } else { format!("https://hanzii.net/search/word/{}?hl=vi", encode(&text.replace(['/', '?', '#'], " "))) };
    let tab = |arg: &str, name: &str, on: bool| format!(r#"<button data-act="hanzii" data-arg="{}" aria-pressed="{on}">{name}</button>"#, escape(arg));
    // Thay hẳn khung mới mỗi lần, để nút Quay lại của trình duyệt không phải lội qua từng từ đã tra.
    html("#hanzii", &format!(r#"<header><div class="hz-tab">{}{}</div><a class="btn icon" href="{url}" target="_blank" rel="noopener" aria-label="Mở Hanzii ở tab mới">{}</a><button class="btn icon" data-act="hanzii-close" aria-label="Đóng Hanzii">{}</button></header>
        <p class="hz-cho" role="status">Đang mở Hanzii, có thể mất vài giây tới vài chục giây</p><iframe src="{url}" title="Từ điển Hanzii" {FRAME}></iframe>"#,
        if text.is_empty() { String::new() } else { tab(&text, "Tra từ", true) }, tab("", "Dịch câu", text.is_empty()), icon("out"), icon("close")));
    class("#hanzii", "open", true);
}
/// Đổi trang thì dẹp ngay, khỏi để ngăn đang trượt lọt vào cảnh chuyển trang.
pub fn drop_now() { if q("#hanzii iframe").is_some() { html("#hanzii", ""); class("#hanzii", "open", false); class("#hanzii", "ngay", true); after(60, || class("#hanzii", "ngay", false)); } }
pub fn close() { class("#hanzii", "open", false); after(450, || if !is_open() { html("#hanzii", "") }); }
