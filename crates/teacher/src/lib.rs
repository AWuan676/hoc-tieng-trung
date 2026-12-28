//! Lão Gà Khô: máy chủ nhỏ trên Cloudflare Workers. Giữ khóa AI và khóa Zalo, tự nhắn đúng giờ, giao bài và chấm bài.
//! Chỉ lưu tiến trình học và tin nhắn; không lưu tên hay email, và không gửi hai thứ đó cho AI.
use hoc_core::{command::{self, Cmd}, exam, habit, progress::Progress, teacher::{self, Moment, Nag, Report}, words::{Word, book}};
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{wasm_bindgen::JsValue, *};

const ZONE: f64 = 7.0 * 3_600_000.0;
const DAY: f64 = 86_400_000.0;
/// Số lần hỏi AI mỗi người mỗi ngày, để một người không dùng hết phần của người kia.
const ASKS: u32 = 60;

#[derive(Deserialize, Clone)]
struct Learner { uid: String, chat: Option<String>, code: String, progress: String, slot: String, surprise: f64, /** Bản cũ của những mục lão vừa đổi, để hoàn tác. */ undo: String }
#[derive(Deserialize)]
struct Msg { who: String, text: String, t: f64 }
#[derive(Deserialize)]
struct Homework { id: f64, made: f64, words: String, due: f64, nag: f64, kind: String, moved: f64 }
#[derive(Deserialize)]
struct Count { n: f64 }

fn now() -> f64 { Date::now().as_millis() as f64 }
fn s(x: &str) -> JsValue { JsValue::from_str(x) }
fn n(x: f64) -> JsValue { JsValue::from_f64(x) }
fn var(env: &Env, k: &str) -> String { env.var(k).map(|v| v.to_string()).unwrap_or_default() }
fn secret(env: &Env, k: &str) -> String { env.secret(k).map(|v| v.to_string()).unwrap_or_default() }

async fn run(env: &Env, sql: &str, args: &[JsValue]) -> Result<()> {
    let r = env.d1("DB")?.prepare(sql).bind(args)?.run().await?;
    if r.success() { Ok(()) } else { Err(Error::RustError(r.error().unwrap_or_default())) }
}
async fn first<T: for<'a> Deserialize<'a>>(env: &Env, sql: &str, args: &[JsValue]) -> Result<Option<T>> { env.d1("DB")?.prepare(sql).bind(args)?.first::<T>(None).await }
async fn all<T: for<'a> Deserialize<'a>>(env: &Env, sql: &str, args: &[JsValue]) -> Result<Vec<T>> { env.d1("DB")?.prepare(sql).bind(args)?.all().await?.results::<T>() }

/// Gọi một địa chỉ JSON; trả về mã và nội dung.
async fn call(method: Method, url: &str, headers: &[(&str, &str)], body: Option<&Value>) -> Result<(u16, Value)> {
    let h = Headers::new();
    for (k, v) in headers { h.set(k, v)?; }
    if body.is_some() { h.set("Content-Type", "application/json")?; }
    let mut init = RequestInit::new();
    init.with_method(method).with_headers(h).with_body(body.map(|b| s(&b.to_string())));
    let mut r = Fetch::Request(Request::new_with_init(url, &init)?).send().await?;
    Ok((r.status_code(), r.json::<Value>().await.unwrap_or(Value::Null)))
}

// ---------- Người học ----------
/// Kiểm tra phiên đăng nhập Google, rồi hỏi kho sách xem người này có trong danh sách không.
async fn who(req: &Request, env: &Env) -> Result<Option<String>> {
    let Some(token) = req.headers().get("Authorization")?.and_then(|t| t.strip_prefix("Bearer ").map(String::from)) else { return Ok(None) };
    let google = if var(env, "GOOGLE").is_empty() { "https://identitytoolkit.googleapis.com".into() } else { var(env, "GOOGLE") };
    let store = if var(env, "STORE").is_empty() { "https://firestore.googleapis.com".into() } else { var(env, "STORE") };
    let (code, v) = call(Method::Post, &format!("{google}/v1/accounts:lookup?key={}", var(env, "API_KEY")), &[("Referer", &format!("{}/", var(env, "SITE")))], Some(&json!({"idToken": token}))).await?;
    let Some(uid) = v["users"][0]["localId"].as_str().filter(|_| code == 200) else { return Ok(None) };
    let url = format!("{store}/v1/projects/{}/databases/(default)/documents/library/1-index?mask.fieldPaths=z", var(env, "PROJECT"));
    let (code, _) = call(Method::Get, &url, &[("Authorization", &format!("Bearer {token}"))], None).await?;
    Ok((code == 200 || code == 404).then(|| uid.to_string()))
}
async fn learner(env: &Env, uid: &str) -> Result<Learner> {
    if let Some(l) = first::<Learner>(env, "SELECT uid, chat, code, progress, slot, surprise, undo FROM learner WHERE uid = ?", &[s(uid)]).await? { return Ok(l); }
    let code = format!("{:06}", (js_sys::Math::random() * 1e6) as u32);
    run(env, "INSERT OR IGNORE INTO learner (uid, code) VALUES (?, ?)", &[s(uid), s(&code)]).await?;
    say(env, uid, "t", "你好！Lão Gà Khô đây. Từ giờ lão xem tiến độ mỗi ngày, nhắc bạn đúng giờ và giao bài theo đúng chỗ bạn hay sai. Có gì chưa hiểu cứ hỏi lão.").await?;
    first::<Learner>(env, "SELECT uid, chat, code, progress, slot, surprise, undo FROM learner WHERE uid = ?", &[s(uid)]).await?.ok_or_else(|| Error::RustError("không tạo được người học".into()))
}
async fn say(env: &Env, uid: &str, who: &str, text: &str) -> Result<()> { run(env, "INSERT INTO msg (uid, who, text, t) VALUES (?, ?, ?, ?)", &[s(uid), s(who), s(text), n(now())]).await }
async fn pending(env: &Env, uid: &str) -> Result<Option<Homework>> { first(env, "SELECT id, made, words, due, nag, kind, moved FROM task WHERE uid = ? AND done IS NULL ORDER BY id DESC LIMIT 1", &[s(uid)]).await }
fn words_of(list: &str) -> Vec<&'static Word> { list.split(' ').filter_map(|w| book().find(w)).collect() }
fn title(w: &[&Word]) -> String { format!("{} từ: {}", w.len(), w.iter().map(|w| w.zh).collect::<Vec<_>>().join(" ")) }

/// Tên gọi bài giao. Bài viết từ trí nhớ thì không được lộ chữ Hán.
fn label(t: &Homework) -> String { let w = words_of(&t.words); if t.kind == "nho" { format!("{} từ viết ra giấy từ trí nhớ (đừng viết chữ Hán của bài này ra)", w.len()) } else if t.kind == "viet" { format!("{}, chép ra giấy", title(&w)) } else { title(&w) } }

// ---------- Zalo ----------
async fn zalo(env: &Env, act: &str, body: Value) -> Result<Value> {
    let token = secret(env, "ZALO_TOKEN");
    if token.is_empty() { return Ok(Value::Null); }
    let base = if var(env, "ZALO").is_empty() { "https://bot-api.zaloplatforms.com".into() } else { var(env, "ZALO") };
    let (code, v) = call(Method::Post, &format!("{base}/bot{token}/{act}"), &[], Some(&body)).await?;
    if v["ok"] != true { console_error!("zalo {act} {code} {}", v["description"]); }
    Ok(v)
}
/// Lão Gà Khô nói: lưu lại để hiện trên web, và gửi qua Zalo nếu đã nối.
async fn speak(env: &Env, l: &Learner, text: &str) -> Result<()> {
    say(env, &l.uid, "t", text).await?;
    if let Some(chat) = &l.chat {
        // Trên web đề hiện thành thẻ bấm được; qua Zalo thì là đường dẫn.
        let text = match exam::split(text) { (said, Some(e)) => format!("{said}\n\nLàm ở {}/hoc-tieng-trung/#/de/{}", var(env, "SITE"), e.encode()), (said, None) => said };
        let (mut text, asks, webs) = command::split(&text);
        if !asks.is_empty() { text += "\n\nNhắn “ừ” để lão làm, “thôi” để giữ nguyên."; }
        for w in webs { text += &match w.path() { Some(p) => format!("\n\n{}: {}/hoc-tieng-trung/{p}", w.label(), var(env, "SITE")), None => format!("\n\n{} thì bạn mở web lên lão mới làm được.", w.label()) }; }
        let short: String = text.chars().take(1900).collect();
        zalo(env, "sendMessage", json!({"chat_id": chat, "text": short, "parse_mode": "markdown"})).await?;
    }
    Ok(())
}

// ---------- AI ----------
/// Tính cách, dùng cho mọi tin.
const VOICE: &str = "Bạn là Lão Gà Khô, một ông lão tu tiên giỏi tiếng Trung, bạn đồng hành của người Việt tự học theo giáo trình New HSK Course 1, 2, 3. Xưng \"lão\", gọi người kia là \"bạn\". Không tự gọi mình là thầy hay lão sư.\n\
Giọng khô khan, tỉnh bơ, hài kiểu ông già, thương người. Viết tiếng Việt như nhắn tin, không bảng, không tiêu đề, không gạch đầu dòng.\n\
CẤM: chửi tục, chê ngu dốt, chê ngoại hình, lôi gia đình ra nói, đuổi người ta đi, bịa số liệu.";
/// Khi người học nhắn tới: trò chuyện như người thường, không biến câu nào thành bài học.
const CHAT: &str = "ĐÂY LÀ TRÒ CHUYỆN BÌNH THƯỜNG. Luật:\n\
1. Trả lời đúng điều được hỏi, đầy đủ, rồi DỪNG. Chuyện gì cũng nói được: tiếng Trung, đời sống, phim, đồ ăn, tâm sự. Không kéo về bài học.\n\
2. KHÔNG đố, KHÔNG kiểm tra, KHÔNG bảo dịch thử hay đặt câu thử, KHÔNG giao việc, KHÔNG nhắc bài tập, hạn, tiến độ, và KHÔNG giục học. Chỉ nói tới những thứ đó khi chính người ta hỏi.\n\
3. Câu cuối cùng là câu kể, không phải câu hỏi. Chỉ hỏi lại khi thật sự không hiểu người ta muốn gì.\n\
4. Hỏi về tiếng Trung thì giải thích ngắn, rõ, kèm một hai câu ví dụ có chữ Hán, pinyin và nghĩa. So sánh hai từ thì nói điểm khác nhau chính trước.\n\
5. Lão không có cuốn sách trước mặt: hỏi nội dung một trang hay một bài khóa mà người ta chưa chép ra thì nói thẳng là lão không nhớ nguyên văn, bảo chụp hoặc chép đoạn đó gửi lão. Hỏi tiến độ thì nói thẳng số liệu trong hồ sơ. Không chắc thì nói không chắc.\n\
6. Chào hỏi hay nói bâng quơ thì đáp một hai câu là đủ. Tối đa 120 từ. Đùa nhiều nhất một câu.\n\
7. Hệ thống làm được theo lời nhắn: ra đề trắc nghiệm, đúng sai, điền từ, xếp câu, nghe đoán từ, gõ phiên âm, ghép cặp, flashcard, tới 200 câu, theo bài, quyển, ngữ pháp, một chữ hay chủ đề; giao bài viết tay rồi chấm ảnh chụp; đặt, đổi, dời lịch học và giờ nhắc; dời hay bỏ bài giao; đổi mức giao bài, nhắn tin, streak; đặt chỗ đang học; xóa tiến trình; mở trang, bật tắt nhạc. Chỉ kể khi được hỏi lão làm được gì. Người ta muốn mà nói chưa rõ thì hỏi lại một câu ngắn, hoặc gợi ý cách nhắn, như “tạo 100 câu trắc nghiệm HSK 1 bài 5”, “2 ngày một bài, nhắc 9 giờ tối”. KHÔNG BAO GIỜ nói đã ghi nhận, đã bỏ, đã đổi hay đã dời gì, vì trong tin này lão chưa làm gì cả; ai đang sai bảo mà lão chưa hiểu thì bảo họ nói lại rõ hơn. KHÔNG tự viết câu hỏi ra tin, KHÔNG BAO GIỜ từ chối hay chê nhiều khi người ta xin đề. RIÊNG khi người ta rõ ràng đang muốn được luyện hay được hỏi về một bài mà nói lòng vòng, trả lời một câu ngắn rồi thêm dòng cuối [[XIN: tạo 20 câu trắc nghiệm bài 6]], viết lại đúng số câu, dạng, bài hay chủ đề họ muốn; hệ thống sẽ ra đề. Hỏi nghĩa, hỏi ngữ pháp, tán gẫu thì TUYỆT ĐỐI không thêm dòng đó.\n\
VÍ DỤ.\n\
Bạn: alo. Lão: Lão đây, vừa hạ kiếm xuống xong. Cứ nói đi, lão nghe.\n\
Bạn: 不 với 没 khác gì lão? Lão: 不 phủ định chuyện hiện tại, tương lai, thói quen: 我不喝茶 (wǒ bù hē chá, tôi không uống trà). 没 phủ định chuyện đã qua: 我没喝茶 (wǒ méi hē chá, tôi chưa uống trà). Gọn lại: 不 là không muốn, 没 là chưa có.\n\
Bạn: hôm nay mệt quá. Lão: Mệt thì nghỉ, kiếm còn phải tra vào vỏ. Pha ấm trà nóng, ngủ sớm một hôm cũng chẳng mất đạo hạnh nào.\n\
Bạn: tối nay ăn gì ngon? Lão: Trời lạnh thì ăn lẩu, 火锅 (huǒguō) là ấm bụng nhất. Lão tu tiên nhịn ăn được chứ thấy nồi lẩu là đạo tâm lung lay.";
/// Khi người học xin bài tập.
const GIVE: &str = "Người học vừa XIN BÀI TẬP. Đáp một hai câu, rồi thêm một dòng cuối đúng dạng [[GIAO: 词, 词, 词]] với 4 tới 8 từ lấy trong hồ sơ. Hệ thống tự ra đề từ dòng đó, đừng tự viết câu hỏi. Muốn đặt hạn thì thêm [[HAN: số giờ]], từ 2 tới 24.";
/// Khi người học xin đề theo một chủ đề: AI chỉ chọn từ, câu hỏi do bộ ra đề dựng.
const TOPIC: &str = "Chọn từ cho một đề luyện tiếng Trung. Trong DANH SÁCH TỪ, tìm mọi từ thật sự thuộc chủ đề được hỏi, từ 6 tới 40 từ, đừng lấy từ không liên quan. Chỉ trả về đúng một dòng: [[TU: 词, 词, 词]]. Không có từ nào hợp thì trả [[TU: ]].";
/// Khi người học xin dời hạn và máy chủ đã quyết xong.
const DELAY: &str = "Người học vừa XIN DỜI HẠN bài. Hệ thống đã quyết, kết quả ở cuối hồ sơ. Đáp một hai câu đúng kết quả đó: được dời thì càm ràm nhẹ mà vẫn cho, hết lượt dời thì từ chối thẳng và bảo làm luôn cho xong. KHÔNG tự viết giờ giấc hay con số, hệ thống ghi ngay bên dưới. Tối đa 40 từ.";
/// Khi tới giờ lão tự nhắn.
const CALL: &str = "ĐÂY LÀ TIN LÃO TỰ NHẮN, làm đúng yêu cầu trong ngoặc (Hệ thống: ...). Chỉ dùng số liệu trong HỒ SƠ.\n\
Khi được bảo MẮNG: ông đồ nổi giận, gắt, dồn dập, nhiều dấu chấm than, mắng tội lười, tội hứa suông, tội để bài mốc; ví von chuyện gà, chuyện kiếm, chuyện khô. Người học tự xin được mắng khi trễ bài, nên cứ mắng cho ra mắng, và chốt bằng việc phải làm ngay.";

/// Bỏ dòng báo bài khỏi tin cũ, kẻo AI bắt chước mà câu nào cũng giao bài.
fn plain(text: &str) -> &str { text.find("\n\n[[").or_else(|| text.find("\n\nBài lão giao:")).or_else(|| text.find("\n\nLàm bài:")).or_else(|| text.find("\n\nHạn mới:")).or_else(|| text.find("\n\nHạn vẫn là")).map_or(text, |i| &text[..i]).trim() }
/// Hỏi AI; `None` nếu chưa có khóa, hết lượt, hoặc mọi model đều bận.
async fn think(env: &Env, rules: &str, brief: &str, talk: &[Msg], parts: Vec<Value>) -> Option<String> {
    let key = secret(env, "GEMINI_KEY");
    if key.is_empty() { return None; }
    // Xem ảnh lâu hơn đọc chữ.
    let looks = parts.iter().any(|p| p.get("inlineData").is_some() || p.get("fileData").is_some());
    let base = if var(env, "GEMINI").is_empty() { "https://generativelanguage.googleapis.com".into() } else { var(env, "GEMINI") };
    let mut contents: Vec<Value> = vec![];
    for m in talk {
        let role = if m.who == "t" { "model" } else { "user" };
        // API cần hai vai xen kẽ, và bắt đầu bằng người học.
        match contents.last_mut() {
            Some(c) if c["role"] == role => if let Some(p) = c["parts"].as_array_mut() { p.push(json!({"text": plain(&m.text)})) },
            None if role == "model" => {}
            _ => contents.push(json!({"role": role, "parts": [{"text": plain(&m.text)}]})),
        }
    }
    match contents.last_mut() { Some(c) if c["role"] == "user" => if let Some(p) = c["parts"].as_array_mut() { p.extend(parts) }, _ => contents.push(json!({"role": "user", "parts": parts})) }
    let body = json!({"systemInstruction": {"parts": [{"text": format!("{VOICE}\n\n{rules}\n\nHỒ SƠ:\n{brief}")}]}, "contents": contents, "generationConfig": {"maxOutputTokens": 1200}});
    for model in var(env, "MODELS").split(',').map(str::trim).filter(|m| !m.is_empty()) {
        // Model quá tải có khi treo cả phút; chờ ngắn rồi hỏi model khác, vì Cloudflare chỉ cho nghĩ 30 giây sau khi trả lời Zalo.
        let url = format!("{base}/v1beta/models/{model}:generateContent");
        let head = [("x-goog-api-key", key.as_str())];
        let asked = std::pin::pin!(call(Method::Post, &url, &head, Some(&body)));
        let limit = std::pin::pin!(Delay::from(std::time::Duration::from_secs(if looks { 16 } else { 9 })));
        let got = match futures_util::future::select(asked, limit).await {
            futures_util::future::Either::Left((r, _)) => r,
            _ => { console_error!("gemini {model} chờ quá lâu"); continue }
        };
        match got {
            Ok((200, v)) => {
                let t: String = v["candidates"][0]["content"]["parts"].as_array().map(|p| p.iter().filter(|x| x["thought"] != true).filter_map(|x| x["text"].as_str()).collect()).unwrap_or_default();
                if !t.trim().is_empty() { console_log!("trả lời bằng {model}"); return Some(t.trim().to_string()); }
            }
            Ok((code, v)) => console_error!("gemini {model} {code} {}", v["error"]["message"]),
            Err(e) => console_error!("gemini {model} {e}"),
        }
    }
    None
}
async fn may_ask(env: &Env, uid: &str) -> Result<bool> {
    let since = teacher::midnight(now(), ZONE);
    let c: Option<Count> = first(env, "SELECT COUNT(*) AS n FROM msg WHERE uid = ? AND who = 's' AND t >= ?", &[s(uid), n(since)]).await?;
    Ok(c.is_none_or(|c| c.n <= ASKS as f64))
}
async fn history(env: &Env, uid: &str, count: u32) -> Result<Vec<Msg>> {
    let mut m: Vec<Msg> = all(env, "SELECT who, text, t FROM msg WHERE uid = ? ORDER BY id DESC LIMIT ?", &[s(uid), n(count as f64)]).await?;
    m.reverse();
    Ok(m)
}

/// Giao bài: thay bài đang chờ nếu học viên chưa làm, để không dồn thành đống.
async fn assign(env: &Env, uid: &str, words: &[&Word], hours: f64, kind: &str) -> Result<()> {
    if words.is_empty() { return Ok(()); }
    run(env, "DELETE FROM task WHERE uid = ? AND done IS NULL", &[s(uid)]).await?;
    let list = words.iter().map(|w| w.zh).collect::<Vec<_>>().join(" ");
    run(env, "INSERT INTO task (uid, made, words, due, kind) VALUES (?, ?, ?, ?, ?)", &[s(uid), n(now()), s(&list), n(teacher::deadline(now(), hours, ZONE)), s(kind)]).await
}
/// Giờ còn lại tới 22 giờ tối nay, cho bài giao hằng ngày.
fn tonight() -> f64 { (teacher::midnight(now(), ZONE) + 22.0 * 3_600_000.0 - now()) / 3_600_000.0 }
fn roll() -> f64 { js_sys::Math::random() }
/// Dòng báo bài ở cuối tin: mấy từ, dạng gì, hạn lúc nào.
async fn notice(env: &Env, uid: &str) -> Result<String> {
    let t = pending(env, uid).await?;
    if let Some(t) = t.as_ref().filter(|t| teacher::is_written(&t.kind)) {
        let w = words_of(&t.words);
        return Ok(format!("\n\nBài lão giao: {} {} từ. Hạn {}.\n{}\nViết xong chụp ảnh gửi lão, ở đây hoặc trên web đều được.", teacher::style_name(&t.kind), w.len(), teacher::clock(t.due, now(), ZONE), teacher::written_sheet(&w, &t.kind)));
    }
    Ok(t.map(|t| format!("\n\nBài lão giao: {}. Hạn {}. Làm ở {}", title(&words_of(&t.words)), teacher::clock(t.due, now(), ZONE), where_to(env))).unwrap_or_default())
}
fn where_to(env: &Env) -> String { format!("{}/hoc-tieng-trung/#/lao-ga-kho", var(env, "SITE")) }

/// Trả lời một tin của học viên. `extra` là ảnh hay tiếng nói gửi kèm.
/// Người học có đang xin bài tập không. Nhắc tới “bài” thôi thì chưa phải xin.
fn wants_task(t: &str) -> bool { teacher::asks_for_task(t) }
async fn answer(env: &Env, l: &Learner, text_in: &str, extra: Vec<Value>) -> Result<()> {
    say(env, &l.uid, "s", text_in).await?;
    if let Some(chat) = &l.chat { let _ = zalo(env, "sendChatAction", json!({"chat_id": chat, "action": "typing"})).await; }
    let p = Progress::decode(&l.progress);
    let r = teacher::report(&p, now(), ZONE);
    if extra.is_empty() {
        // Lão vừa hỏi lại “chắc chưa” thì câu này là câu trả lời.
        let asked = history(env, &l.uid, 4).await?.iter().rev().find(|m| m.who == "t").map(|m| command::split(&m.text).1).unwrap_or_default();
        if !asked.is_empty() { match command::verdict(text_in) { Some(true) => return obey(env, l, p, asked, true, text_in).await, Some(false) => return speak(env, l, "Ừ, lão để nguyên.").await, None => {} } }
        if let Some(kind) = teacher::asks_for_writing(text_in) { return give_writing(env, l, &p, &r, kind).await; }
    }
    if let Some(w) = exam::wants(text_in) { return hand_exam(env, l, &p, &r, &w).await; }
    let calendar = ["lịch", "lộ trình", "cả quyển", "lich"].iter().any(|k| text_in.to_lowercase().contains(k));
    if teacher::asks_for_delay(text_in) && !calendar { if let Some(t) = pending(env, &l.uid).await? { return delay(env, l, &r, &t, text_in).await; } }
    if extra.is_empty() && command::may_be_command(text_in) {
        // AI hiểu được cả câu nhiều ý; mấy câu quen thuộc bắt bằng quy tắc chỉ để dành lúc AI nghẽn hay hết lượt.
        let mut cmds = command::quick(text_in);
        if cmds != [Cmd::Undo] && may_ask(env, &l.uid).await? { let better = translate(env, l, &p).await?; if !better.is_empty() { cmds = better; } }
        if !cmds.is_empty() { return obey(env, l, p, cmds, false, text_in).await; }
    }
    let ask = wants_task(text_in);
    let reply = if may_ask(env, &l.uid).await? {
        let talk = history(env, &l.uid, 12).await?;
        // Không hỏi tới việc học thì khỏi đưa hồ sơ, để AI không có gì mà nhắc.
        let brief = if ask || teacher::asks_about_study(text_in) { facts(env, l, &r).await? } else { teacher::level(&r) };
        think(env, if ask { GIVE } else { CHAT }, &brief, &talk, extra).await
    } else { None };
    if let (Some(x), false) = (&reply, ask) { if let (_, Some(w)) = teacher::restated(text_in, x) { return hand_exam(env, l, &p, &r, &w).await; } }
    let reply = reply.map(|x| teacher::restated("", &x).0);
    // Lệnh giao bài chỉ có hiệu lực khi được xin; AI tự ý viết thì bỏ đi.
    let (mut text, mut words, mut hours) = (String::new(), vec![], None);
    if let Some(reply) = &reply { let (rest, h) = teacher::hours(reply); let (rest, w) = teacher::orders(&rest); text = rest; if ask { (words, hours) = (w, h); } }
    if text.is_empty() { text = if reply.is_some() { "Được, lão ghi rồi." } else { "Đường mây đang nghẽn, hoặc hôm nay lão hết lượt trả lời rồi. Lát nữa bạn nhắn lại thử nhé. Ra đề, flashcard với dời hạn thì lão vẫn làm được ngay." }.into(); }
    if ask {
        // Model nhỏ hay quên dòng giao bài, hoặc chọn chữ không có trong sách; đã xin thì vẫn phải có đủ bài.
        if words.len() < 4 && (!words.is_empty() || pending(env, &l.uid).await?.is_none()) {
            let n = if text_in.contains("ngắn") { 5 } else { r.set.words(1.0) };
            // Người mới chưa học từ nào thì lấy từ của bài đang tới lượt.
            for w in teacher::pick(&p, &r, now(), n).into_iter().chain(book().of(r.lesson.unwrap_or(1))) { if words.len() < n && !words.iter().any(|x| x.zh == w.zh) { words.push(w); } }
        }
        if !words.is_empty() { assign(env, &l.uid, &words, hours.unwrap_or_else(tonight), "").await?; }
        text += &notice(env, &l.uid).await?;
    }
    speak(env, l, &text).await
}
/// Ra đề theo lời xin. Đề nằm gọn trong mã ở cuối tin, web dựng câu hỏi từ mã đó.
async fn hand_exam(env: &Env, l: &Learner, p: &Progress, r: &Report, w: &exam::Want) -> Result<()> {
    let topic = match &w.topic { Some(t) => about(env, l, t).await?, None => vec![] };
    let mut known: Vec<&'static Word> = if w.known { book().words.iter().filter(|x| p.0.contains_key(x.zh)).collect() } else { vec![] };
    hoc_core::words::shuffle(&mut known, roll);
    known.truncate(150);
    let weak = if w.weak { r.weak.iter().copied().chain(book().words.iter().filter(|x| p.0.get(x.zh).is_some_and(|k| k.level == 0))).fold(vec![], |mut v: Vec<&'static Word>, x| { if v.len() < 60 && !v.iter().any(|y| y.zh == x.zh) { v.push(x); } v }) } else { vec![] };
    let last = history(env, &l.uid, 14).await?.iter().rev().find_map(|m| exam::split(&m.text).1);
    let made = exam::settle(w, &exam::Now { lesson: r.lesson, volume: r.volume, known, weak, topic, last: last.as_ref(), seed: (roll() * 1e6) as u32 + 1 });
    let text = match made { Ok(e) => format!("{}\n\n{}", exam::handing(w, &e, roll()), e.tag()), Err(why) => why };
    speak(env, l, &text).await
}
/// Từ trong sách hợp một chủ đề: hỏi AI, hết lượt thì dò theo nghĩa tiếng Việt.
async fn about(env: &Env, l: &Learner, topic: &str) -> Result<Vec<&'static Word>> {
    if may_ask(env, &l.uid).await? { let w = choose(env, topic).await; if w.len() > 3 { return Ok(w); } }
    Ok(book().words.iter().filter(|w| w.vi.to_lowercase().contains(topic)).take(60).collect())
}
async fn choose(env: &Env, topic: &str) -> Vec<&'static Word> {
    let list = format!("DANH SÁCH TỪ: {}", book().words.iter().map(|w| w.zh).collect::<Vec<_>>().join(" "));
    think(env, TOPIC, &list, &[], vec![json!({"text": format!("Chủ đề: {topic}")})]).await.map_or(vec![], |x| teacher::topic_words(&x))
}
/// Xin dời hạn: máy chủ quyết theo số lần đã dời, AI chỉ lo lời nói.
async fn delay(env: &Env, l: &Learner, r: &Report, t: &Homework, said: &str) -> Result<()> {
    let left = teacher::DELAYS.saturating_sub(t.moved as u32);
    let new = teacher::delayed(said, t.due, now(), ZONE);
    if new.is_none() { return speak(env, l, &format!("Hạn đang là {} rồi, khỏi dời. Lão không trừ lượt nào cả.", teacher::clock(t.due, now(), ZONE))).await; }
    let (result, foot, spare) = if left == 0 {
        ("KẾT QUẢ: KHÔNG được dời nữa, bài này đã dời hết lượt.".to_string(), format!("Hạn vẫn là {}, đã dời đủ {} lần.", teacher::clock(t.due, now(), ZONE), teacher::DELAYS), "Hết lượt dời rồi. Ngồi xuống làm luôn cho xong, có mấy từ thôi mà.")
    } else {
        let due = new.unwrap_or(t.due);
        // Hạn mới thì đồng hồ giục và mắng cũng tính lại từ đầu.
        run(env, "UPDATE task SET due = ?, moved = moved + 1, nag = 0 WHERE id = ? AND done IS NULL", &[n(due), n(t.id)]).await?;
        let more = left - 1;
        ("KẾT QUẢ: ĐÃ cho dời hạn.".to_string(), format!("Hạn mới: {}. {}", teacher::clock(due, now(), ZONE), if more > 0 { format!("Bài này còn dời được {more} lần.") } else { "Bài này hết lượt dời rồi nhé.".into() }), "Thôi được, lão dời cho. Bận thì lo việc đi, nhưng đừng để lão ngồi ngóng.")
    };
    let words = if may_ask(env, &l.uid).await? { think(env, DELAY, &format!("{}{result}", teacher::level(r)), &history(env, &l.uid, 4).await?, vec![]).await } else { None };
    let words = words.map(|x| teacher::orders(&teacher::hours(&x).0).0).filter(|x| !x.is_empty()).unwrap_or_else(|| spare.into());
    speak(env, l, &format!("{words}\n\n{foot}")).await
}
/// Dịch câu nói thành lệnh. AI chỉ được viết lệnh trong danh sách; lệnh sai thì `command::parse` bỏ.
const ORDER: &str = "Dịch câu cuối của người học thành LỆNH cho trang học tiếng Trung. Chỉ trả về đúng một dòng [[LENH: ...]], nhiều lệnh thì cách nhau bằng dấu chấm phẩy. Câu đó chỉ là câu hỏi, lời than hay tán gẫu, không sai bảo gì, thì trả [[LENH: ]].\n\
LỊCH HỌC: nhip N (N ngày một bài, 1 tới 14, đặt lịch mới từ hôm nay; nói “mấy bài một tuần” thì lấy 7 chia cho số bài rồi làm tròn, 3 bài một tuần là nhip 2). gio H (giờ nhắc học, 5 tới 23, giờ 24). doi_lich N (lùi lịch N ngày tính từ hạn hiện tại, hoặc từ hôm nay nếu đang trễ; N âm là kéo sớm). rut_doi (rút lại lần dời lịch vừa rồi). bo_lich (bỏ hẳn lịch).\n\
BÀI LÃO GIAO: doi_bai (dời hạn bài giao). huy_bai (bỏ bài đang giao).\n\
CÀI ĐẶT: giao 0..3 (lão tự giao bài: 0 không, 1 ít, 2 vừa, 3 nhiều). dodai 0..2 (độ dài bài: ngắn, vừa, dài). nhan 0..3 (lão nhắn tin: 0 im lặng, 1 ít, 2 vừa, 3 nhiều). streak 0/1 (tắt, bật).\n\
TIẾN TRÌNH: hoc hskV.B K (đặt chỗ đang học ở quyển V bài B buổi K; người ta nói đã học tới đâu rồi, hay muốn nhảy tới bài nào). xoa CHỖ PHẦN (CHỖ là tat_ca, hskV hoặc hskV.B; PHẦN là tat_ca hoặc vài chữ cách nhau bằng dấu phẩy, CHỈ lấy đúng phần được nói tới: tu là từ đã học và lịch ôn, buoc là dấu đã học xong từng bước từng buổi, diem là điểm và đáp án bài tập, lich là lịch học). nho 词 / quen 词 (đánh dấu một từ đã nhớ hoặc chưa nhớ, ghi thẳng chữ Hán: “đánh dấu 学生 là nhớ rồi” thì nho 学生). hoantac (trả lại như trước lệnh vừa rồi).\n\
TRANG WEB: mo trangchu|lotrinh|bai|ontap|flashcard|tratu|sach|tientrinh|lao, hoặc mo hskV.B (mở trang một bài). nhac bat|tat|doi (nhạc nền). quyen V (chuyển sang xem quyển V).\n\
Dựa vào TÌNH HÌNH để tính số ngày và chọn mức. Ví dụ: “bận tới thứ Sáu” khi hạn là thứ Tư thì doi_lich 2. “giao ít lại” khi đang vừa thì giao 1. “tao học xong bài 4 hsk1 rồi” thì hoc hsk1.5 1. “đừng nhắn nữa” thì nhan 0.";
async fn translate(env: &Env, l: &Learner, p: &Progress) -> Result<Vec<Cmd>> {
    let task = pending(env, &l.uid).await?.map_or("Không có bài giao nào đang chờ.\n".to_string(), |t| format!("Có một bài giao đang chờ, hạn {}.\n", teacher::clock(t.due, now(), ZONE)));
    Ok(orders(think(env, ORDER, &format!("TÌNH HÌNH: {}{task}", command::summary(p, now(), ZONE)), &history(env, &l.uid, 4).await?, vec![]).await))
}
fn orders(reply: Option<String>) -> Vec<Cmd> { let x = reply.unwrap_or_default(); x.split_once("[[LENH:").map(|(_, r)| command::parse(r.split("]]").next().unwrap_or(""))).unwrap_or_default() }
/// Làm các lệnh. Việc khó lấy lại thì hỏi trước, trừ khi `sure`.
async fn obey(env: &Env, l: &Learner, mut p: Progress, cmds: Vec<Cmd>, sure: bool, said: &str) -> Result<()> {
    let r = teacher::report(&p, now(), ZONE);
    if cmds.contains(&Cmd::DelayTask) { if let Some(t) = pending(env, &l.uid).await? { return delay(env, l, &r, &t, said).await; } }
    if cmds.contains(&Cmd::Undo) {
        let Some((keys, old)) = l.undo.split_once('\n') else { return speak(env, l, "Có gì mới đâu mà trả lại.").await };
        let keys: Vec<String> = keys.split('\t').map(String::from).collect();
        p.restore(&keys, &Progress::decode(old), now());
        run(env, "UPDATE learner SET progress = ?, undo = '' WHERE uid = ?", &[s(&p.encode()), s(&l.uid)]).await?;
        return speak(env, l, "Đã trả lại như trước lúc lão chỉnh.").await;
    }
    let (ask, go): (Vec<Cmd>, Vec<Cmd>) = cmds.into_iter().partition(|c| c.is_risky() && !sure);
    let (before, mut keys, mut told, mut tags) = (p.clone(), vec![], vec![], String::new());
    for (i, c) in go.iter().enumerate() {
        match c {
            Cmd::Web(w) => { told.push(format!("{}.", w.label())); tags += &format!("\n\n{}", command::web_tag(w)); }
            Cmd::DropTask => told.push(if pending(env, &l.uid).await?.is_some() { run(env, "DELETE FROM task WHERE uid = ? AND done IS NULL", &[s(&l.uid)]).await?; "Đã bỏ bài giao đang chờ.".into() } else { "Có bài nào đang chờ đâu mà bỏ.".into() }),
            Cmd::DelayTask => told.push("Không có bài giao nào để dời hạn.".into()),
            // Mỗi lệnh lệch nhau một chút thời gian, để hai lệnh đụng cùng một mục thì lệnh sau thắng.
            c => match command::apply(c, &mut p, now() + i as f64, ZONE) { Ok((x, k)) => { told.push(x); keys.extend(k); } Err(why) => if !why.is_empty() { told.push(why) } },
        }
    }
    if !keys.is_empty() {
        keys.sort();
        keys.dedup();
        let mut old = before;
        old.0.retain(|k, _| keys.contains(k));
        old.1.retain(|k, _| keys.contains(k));
        old.2.clear();
        run(env, "UPDATE learner SET progress = ?, undo = ? WHERE uid = ?", &[s(&p.encode()), s(&format!("{}\n{}", keys.join("\t"), old.encode())), s(&l.uid)]).await?;
        if keys.iter().any(|k| !k.starts_with(habit::SETTINGS)) { told.push("Không ưng thì nhắn “hoàn tác”.".into()); }
    }
    let plans: Vec<String> = ask.iter().map(|c| command::preview(c, &p)).filter(|x| !x.is_empty()).collect();
    if plans.is_empty() && !ask.is_empty() { told.push("Chỗ đó trống trơn, có gì đâu mà xóa.".into()); }
    if !plans.is_empty() { told.push(format!("Lão sắp {}. Chắc chưa?", plans.join("; "))); tags += &format!("\n\n{}", command::ask_tag(&ask)); }
    speak(env, l, &(told.join(" ") + &tags)).await
}

// ---------- Bài viết tay ----------
async fn give_writing(env: &Env, l: &Learner, p: &Progress, r: &Report, kind: &str) -> Result<()> {
    let count = r.set.words(0.5).min(6);
    let mut words = teacher::pick(p, r, now(), count);
    for w in book().of(r.lesson.unwrap_or(1)) { if words.len() < count && !words.iter().any(|x| x.zh == w.zh) { words.push(w); } }
    assign(env, &l.uid, &words, 24.0, kind).await?;
    let text = if kind == "nho" { "Cất sách đi. Nhìn nghĩa mà viết chữ ra giấy, quên chữ nào thì để trống chữ đó, đừng lén mở từ điển." } else { "Lấy giấy bút ra. Vừa viết vừa đọc thành tiếng, chữ nó mới ngấm vào tay." };
    speak(env, l, &format!("{text}{}", notice(env, &l.uid).await?)).await
}
const MARK: &str = "Bạn đang CHẤM ẢNH bài viết tay chữ Hán. Danh sách từ phải viết nằm trong hồ sơ. Xem thật kỹ ảnh, tìm từng từ:\n\
- Đúng (=1): nhận ra đúng từ đó, đủ nét, đúng bộ. Chữ xấu nhưng đúng vẫn là đúng.\n\
- Sai (=0): thiếu nét, thừa nét, sai bộ, viết nhầm chữ khác, hoặc không thấy trong ảnh.\n\
Chỉ chấm thứ thật sự thấy trong ảnh, không đoán. Nhận xét ngắn: chữ nào sai thì nói rõ sai chỗ nào và sửa ra sao, chữ nào đẹp thì khen một câu. Bài chép nhiều lần thì lấy lần viết tốt nhất để chấm, thiếu số lần thì nhắc. Tối đa 90 từ.\n\
Cuối tin luôn có đúng một dòng: [[CHAM: 词=1; 词=0]] cho mọi từ trong danh sách. Ảnh mờ, tối, hoặc không phải bài viết tay chữ Hán thì nói thẳng, xin ảnh khác, và ghi [[CHAM: ?]].";
/// Ảnh người học gửi: đang có bài viết tay thì chấm, không thì xem và nhận xét như thường.
async fn photo(env: &Env, l: &Learner, image: Value, note: &str) -> Result<()> {
    let Some(t) = pending(env, &l.uid).await?.filter(|t| teacher::is_written(&t.kind)) else {
        return answer(env, l, &format!("(gửi một ảnh) {note}"), vec![image, json!({"text": "(Hệ thống: nếu là ảnh vở viết chữ Hán, hãy xem từng chữ: chữ nào sai nét, thiếu nét, lệch bộ thì chỉ ra và nói cách sửa; chữ đẹp thì khen. Không đọc được thì nói thẳng và xin ảnh rõ hơn.)"})]).await;
    };
    say(env, &l.uid, "s", &format!("(gửi ảnh bài viết) {note}")).await?;
    let words = words_of(&t.words);
    let list = format!("Từ phải viết: {}.", words.iter().map(|w| format!("{} ({}, {})", w.zh, w.py, w.vi)).collect::<Vec<_>>().join("; "));
    if !may_ask(env, &l.uid).await? { return speak(env, l, "Hôm nay lão xem ảnh hết lượt rồi. Giữ bài đó, mai gửi lại lão chấm.").await; }
    let Some(reply) = think(env, MARK, &list, &[], vec![image, json!({"text": "Chấm bài viết tay trong ảnh này."})]).await else { return speak(env, l, "Mắt lão đang mờ, chưa xem được ảnh. Một lát nữa gửi lại giúp lão, bài vẫn còn đó.").await };
    let (said, marks) = teacher::marks(&reply, &words);
    let Some(marks) = marks else { return speak(env, l, if said.is_empty() { "Ảnh này lão không đọc ra chữ nào. Chụp lại gần hơn, đủ sáng, thẳng trang giấy." } else { &said }).await };
    let good = marks.iter().filter(|m| m.1).count();
    let missed: Vec<&Word> = marks.iter().filter(|m| !m.1).map(|m| m.0).collect();
    let mut p = Progress::decode(&l.progress);
    let done = format!("{good}/{}|{}", marks.len(), missed.iter().map(|w| w.zh).collect::<Vec<_>>().join(" "));
    p.set_note(&format!("@g{}", t.id), &done, now());
    for (i, (w, ok)) in marks.iter().enumerate() { teacher::note_answer(&mut p, w.zh, *ok, now() + i as f64); }
    habit::touch(&mut p, now(), ZONE);
    run(env, "UPDATE task SET done = ? WHERE id = ? AND done IS NULL", &[s(&done), n(t.id)]).await?;
    run(env, "UPDATE learner SET progress = ? WHERE uid = ?", &[s(&p.encode()), s(&l.uid)]).await?;
    let foot = if missed.is_empty() { "Đủ cả. Bài này xong.".to_string() } else { format!("Viết lại mỗi chữ sai 5 lần: {}.", missed.iter().map(|w| w.zh).collect::<Vec<_>>().join(" ")) };
    speak(env, l, &format!("{said}\n\nĐúng {good}/{} từ. {foot}", marks.len())).await
}
/// Tải ảnh từ Zalo rồi gửi kèm thẳng cho AI, vì AI không phải lúc nào cũng mở được đường dẫn của Zalo.
async fn fetch_image(url: &str) -> Option<Value> {
    let mut r = Fetch::Url(url.parse().ok()?).send().await.ok()?;
    if r.status_code() != 200 { return None; }
    let mime = r.headers().get("Content-Type").ok().flatten().filter(|m| m.starts_with("image/")).unwrap_or("image/jpeg".into());
    let b = r.bytes().await.ok().filter(|b| b.len() < 8_000_000)?;
    Some(json!({"inlineData": {"mimeType": mime, "data": base64(&b)}}))
}
fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len() / 3 * 4 + 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { out.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }); }
    }
    out
}
async fn facts(env: &Env, l: &Learner, r: &Report) -> Result<String> {
    let mut b = teacher::brief(r) + &command::summary(&Progress::decode(&l.progress), now(), ZONE);
    if let Some(n) = r.lesson { b += &format!("Từ của bài đang học: {}.\n", book().of(n).iter().map(|w| w.zh).collect::<Vec<_>>().join(" ")); }
    if let Some(t) = pending(env, &l.uid).await? {
        let over = t.due > 0.0 && now() > t.due;
        b += &format!("{}: {}, hạn {}{}.\n", if over { "BÀI GIAO ĐÃ QUÁ HẠN, CHƯA LÀM" } else { "Bài đã giao, chưa làm, còn hạn" }, label(&t), teacher::clock(t.due, now(), ZONE), if over { format!(", trễ {:.0} giờ", ((now() - t.due) / 3_600_000.0).ceil()) } else { String::new() });
    }
    let hour = ((now() + ZONE) % DAY / 3_600_000.0) as u32;
    Ok(b + &format!("Bây giờ là {hour} giờ ở Việt Nam.\n"))
}

// ---------- Tự nhắn theo giờ ----------
/// Bài đang chờ: sắp hết hạn thì giục, quá hạn thì mắng, càng để lâu càng gắt.
async fn chase(env: &Env, l: &Learner, r: &Report, hour: u32) -> Result<bool> {
    let Some(t) = pending(env, &l.uid).await? else { return Ok(false) };
    let Some((stage, level)) = teacher::nag(t.nag as u32, t.made, t.due, now(), hour, r.set.talk) else { return Ok(false) };
    run(env, "UPDATE task SET nag = ? WHERE id = ?", &[n(stage as f64), n(t.id)]).await?;
    let ask = match level {
        Nag::Warn => "(Hệ thống: bài giao sắp hết hạn. Nhắn giục ngắn, nhấp nhổm, dọa nhẹ là trễ sẽ bị mắng. Tối đa 35 từ. Đừng ghi đường dẫn.)",
        Nag::Scold(1) => "(Hệ thống: bài giao vừa quá hạn mà chưa làm. MẮNG ngay, gắt, bất ngờ, 40 tới 60 từ. Đừng ghi đường dẫn.)",
        Nag::Scold(2) => "(Hệ thống: mắng rồi mà vẫn chưa làm. MẮNG to hơn lần trước, dồn dập, không lặp lại câu cũ, 50 tới 80 từ. Đừng ghi đường dẫn.)",
        Nag::Scold(_) => "(Hệ thống: trễ sang ngày khác. MẮNG một trận ra trò, kể tội từng ngày, không lặp lại câu cũ, rồi ra lệnh làm ngay, 60 tới 100 từ. Đừng ghi đường dẫn.)",
    };
    let said = think(env, CALL, &facts(env, l, r).await?, &history(env, &l.uid, 6).await?, vec![json!({"text": ask})]).await.map(|x| teacher::orders(&teacher::hours(&x).0).0).filter(|x| !x.is_empty());
    let text = match said { Some(x) => x + &notice(env, &l.uid).await?, None => format!("{}\n\nLàm bài: {}", teacher::scolding(level, &label(&t), &teacher::clock(t.due, now(), ZONE), roll()), where_to(env)) };
    speak(env, l, &text).await?;
    Ok(true)
}
/// Bài đột xuất vào giờ ngẫu nhiên: AI tự chọn từ trong rổ đã học và tự đặt hạn.
async fn ambush(env: &Env, l: &Learner, p: &Progress, r: &Report, hour: u32) -> Result<bool> {
    let t = now();
    let idle = r.idle.unwrap_or(0);
    let plan = async |at: f64| run(env, "UPDATE learner SET surprise = ? WHERE uid = ?", &[n(at), s(&l.uid)]).await;
    // Người mới: lần đầu tới sớm, trong vài giờ.
    let Some((_, longest)) = r.set.gap() else { return Ok(false) };
    if l.surprise <= 0.0 { plan(t + (0.5 + 4.0 * roll()) * 3_600_000.0).await?; return Ok(false); }
    // Vừa chọn giao nhiều hơn thì lịch hẹn cũ có thể quá xa, hẹn lại theo mức mới.
    if idle <= 5 && l.surprise - t > longest * 3_600_000.0 { if let Some(at) = teacher::next_surprise(t, idle, roll(), r.set) { plan(at).await?; } return Ok(false); }
    if t < l.surprise || !(9..=20).contains(&hour) || pending(env, &l.uid).await?.is_some() { return Ok(false); }
    if let Some(at) = teacher::next_surprise(t, idle, roll(), r.set) { plan(at).await?; }
    let pool = teacher::pool(p, r, t, 20, roll);
    let count = r.set.words(roll());
    let hours = [2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 24.0][(roll() * 7.0) as usize % 7];
    let (kind, what) = teacher::STYLES[(roll() * teacher::STYLES.len() as f64) as usize % teacher::STYLES.len()];
    let written = teacher::is_written(kind);
    let (count, hours) = if written { (count.min(6), f64::max(hours, 6.0)) } else { (count, hours) };
    let basket = pool.iter().map(|w| format!("{} ({})", w.zh, w.vi)).collect::<Vec<_>>().join("; ");
    let ask = format!("(Hệ thống: GIAO BÀI ĐỘT XUẤT. Nhắn bất ngờ như kiểm tra miệng, 25 tới 50 từ, nói vì sao chọn mấy từ này, dọa rằng trễ hạn là lão mắng. Dạng bài: {what}. Chọn {count} từ hợp nhau, CHỈ lấy trong rổ: {basket}. Hạn khoảng {hours} giờ, bạn được đổi cho hợp lý. Không tự viết giờ hết hạn hay đường dẫn. Cuối tin ghi đủ hai dòng: [[GIAO: 词, 词]] và [[HAN: số giờ]].)");
    let said = think(env, CALL, &facts(env, l, r).await?, &history(env, &l.uid, 6).await?, vec![json!({"text": ask})]).await;
    let (text, chosen, limit) = match said { Some(x) => { let (x, h) = teacher::hours(&x); let (x, w) = teacher::orders(&x); (x, w, h) } None => (String::new(), vec![], None) };
    // AI chọn ngoài rổ thì bỏ; còn ít quá thì lấy theo thứ tự đã xáo.
    let mut words: Vec<&'static Word> = chosen.into_iter().filter(|w| pool.iter().any(|x| x.zh == w.zh)).collect();
    if words.len() < 3 { words = pool.iter().copied().take(count).collect(); }
    if words.is_empty() { return Ok(false); }
    words.truncate(if written { 6 } else { 12 });
    assign(env, &l.uid, &words, limit.unwrap_or(hours).clamp(if written { 4.0 } else { 2.0 }, 24.0), kind).await?;
    // Viết từ trí nhớ mà lão lỡ nhắc chữ thì lộ đề.
    let text = if kind == "nho" && words.iter().any(|w| text.contains(w.zh)) { "Kiểm tra mặt chữ đột xuất! Lấy giấy bút ra, nhìn nghĩa mà viết. Trễ hạn là lão mắng đấy.".into() } else { text };
    let text = if text.is_empty() { format!("Kiểm tra đột xuất! Cất điện thoại, à không, cầm điện thoại lên làm bài. Lần này {what}.") } else { text };
    speak(env, l, &(text + &notice(env, &l.uid).await?)).await?;
    Ok(true)
}
async fn rounds(env: &Env) -> Result<()> {
    let t = now();
    let hour = ((t + ZONE) % DAY / 3_600_000.0) as u32;
    let slot = format!("{:.0}-{hour}", (t + ZONE) / DAY - 0.5);
    let list: Vec<Learner> = all(env, "SELECT uid, chat, code, progress, slot, surprise, undo FROM learner", &[]).await?;
    for l in list {
        let p = Progress::decode(&l.progress);
        let r = teacher::report(&p, t, ZONE);
        // Mỗi giờ một người chỉ nhận một tin: giục và mắng trước, rồi bài đột xuất, rồi lời nhắc hằng ngày.
        match chase(env, &l, &r, hour).await { Ok(true) => continue, Ok(false) => {} Err(e) => console_error!("giục {e}") }
        if l.slot == slot { continue; }
        match ambush(env, &l, &p, &r, hour).await { Ok(true) => continue, Ok(false) => {} Err(e) => console_error!("bài đột xuất {e}") }
        let Some(m) = teacher::moment(&r, hour) else { continue };
        run(env, "UPDATE learner SET slot = ? WHERE uid = ?", &[s(&slot), s(&l.uid)]).await?;
        let task = pending(env, &l.uid).await?.map(|t| label(&t));
        // Hỏi han thì lúc có lúc không, cho giống người thật.
        if m == Moment::Hello && roll() > 0.6 { continue; }
        let ask = match m {
            Moment::Hello => "(Hệ thống: tự dưng nhớ tới người học nên nhắn hỏi han một câu, hoặc kể một chuyện vui, một câu tục ngữ Trung Quốc kèm pinyin và nghĩa. KHÔNG nhắc học, không nhắc bài, không giao bài. Tối đa 35 từ.)",
            Moment::Streak => "(Hệ thống: chuỗi ngày học của người ta sắp đứt vì hôm nay chưa học. Nhắn ngắn, sốt ruột, nói đúng số ngày trong hồ sơ, bảo ôn vài từ là giữ được lửa. Tối đa 35 từ.)",
            Moment::Morning => "(Hệ thống: buổi sáng. Hãy chủ động nhắn học viên: hôm nay học tới bước nào, nhắc bài đã giao nếu hồ sơ có. Không đố, không tự nghĩ ra bài tập. Tối đa 60 từ.)",
            Moment::Noon => "(Hệ thống: buổi trưa, học viên đang trễ hạn và hôm nay chưa học. Hãy chủ động nhắn thúc giục, đề nghị làm một bước trong 15 phút. Không đố, không tự nghĩ ra bài tập. Tối đa 50 từ.)",
            Moment::Evening => "(Hệ thống: tới giờ học buổi tối. Nếu hôm nay đã học thì khen cụ thể và nói việc tiếp theo; nếu chưa thì nhắc học ngay. Không đố, không tự nghĩ ra bài tập. Tối đa 60 từ.)",
        };
        let said = think(env, CALL, &facts(env, &l, &r).await?, &history(env, &l.uid, 6).await?, vec![json!({"text": ask})]).await;
        let text = said.map(|x| teacher::orders(&teacher::hours(&x).0).0).filter(|x| !x.is_empty()).unwrap_or_else(|| teacher::message(&r, m, task.as_deref()));
        let link = if matches!(m, Moment::Hello | Moment::Streak) { String::new() } else { notice(env, &l.uid).await? };
        if let Err(e) = speak(env, &l, &(text + &link)).await { console_error!("nhắn {e}"); }
    }
    // Tin cũ hơn ba tháng thì bỏ.
    run(env, "DELETE FROM msg WHERE t < ?", &[n(t - 90.0 * DAY)]).await
}

// ---------- Web gọi tới ----------
#[derive(Deserialize)]
struct Sync { progress: String }
#[derive(Deserialize)]
struct Photo { image: String, #[serde(default)] note: String, #[serde(default)] progress: String }
#[derive(Deserialize)]
struct Chat { text: String, /** Ảnh và danh sách từ, chỉ dùng khi thử. */ #[serde(default)] image: String, #[serde(default)] words: String, #[serde(default)] progress: String, /** Các tin trước, chỉ dùng khi thử; người học và lão xen kẽ. */ #[serde(default)] before: Vec<String> }

/// `mine` là tiến trình máy người học vừa gửi; trả kèm những gì lão đã đổi mà máy đó chưa có.
async fn state(env: &Env, uid: &str, mine: &str) -> Result<Value> {
    let l = learner(env, uid).await?;
    let msgs: Vec<Value> = history(env, uid, 60).await?.into_iter().map(|m| json!({"who": m.who, "text": m.text, "t": m.t})).collect();
    let task = pending(env, uid).await?.map(|t| json!({"id": t.id, "made": t.made, "words": t.words, "due": t.due, "kind": t.kind}));
    Ok(json!({"msgs": msgs, "task": task, "zalo": l.chat.is_some(), "code": l.code, "bot": var(env, "BOT"), "ai": !secret(env, "GEMINI_KEY").is_empty(), "patch": if mine.is_empty() { String::new() } else { Progress::decode(&l.progress).newer_than(&Progress::decode(mine)).encode() }}))
}
/// Gộp tiến trình của máy người học vào bản ở đây. Bản ở đây có thể mới hơn, vì lão vừa chỉnh lịch hay chấm bài.
async fn absorb(env: &Env, uid: &str, mine: &str) -> Result<Progress> {
    let mut p = Progress::decode(&learner(env, uid).await?.progress);
    p.merge(&Progress::decode(mine));
    run(env, "UPDATE learner SET progress = ?, seen = ? WHERE uid = ?", &[s(&p.encode()), n(now()), s(uid)]).await?;
    Ok(p)
}
/// Nhận tiến trình mới; bài giao vừa nộp thì chấm và nhận xét.
async fn sync(env: &Env, uid: &str, progress: &str) -> Result<()> {
    let p = absorb(env, uid, progress).await?;
    let Some(t) = pending(env, uid).await? else { return Ok(()) };
    let Some(done) = p.note(&format!("@g{}", t.id)).map(String::from) else { return Ok(()) };
    run(env, "UPDATE task SET done = ? WHERE id = ? AND done IS NULL", &[s(&done), n(t.id)]).await?;
    let mut f = done.split('|');
    let (good, size) = f.next().and_then(|x| x.split_once('/')).map_or((0, 1), |(a, b)| (a.parse().unwrap_or(0), b.parse().unwrap_or(1)));
    let missed = words_of(f.next().unwrap_or(""));
    let l = learner(env, uid).await?;
    let late = if t.due > 0.0 && now() > t.due { let h = ((now() - t.due) / 3_600_000.0).ceil(); format!("Nộp trễ {h:.0} giờ, lão ghi sổ rồi đấy. ") } else { String::new() };
    speak(env, &l, &(late + &teacher::verdict(good, size, &missed))).await
}

fn cors(env: &Env, req: &Request, r: Result<Response>) -> Result<Response> {
    let mut r = r.or_else(|e| { console_error!("{e}"); Response::error("lỗi máy chủ", 500) })?;
    let from = req.headers().get("Origin")?.unwrap_or_default();
    if from == var(env, "SITE") || from.starts_with("http://localhost:") {
        let h = r.headers_mut();
        h.set("Access-Control-Allow-Origin", &from)?;
        h.set("Access-Control-Allow-Headers", "Authorization, Content-Type")?;
        h.set("Vary", "Origin")?;
    }
    Ok(r)
}

#[event(fetch)]
async fn main(mut req: Request, env: Env, ctx: Context) -> Result<Response> {
    let path = req.path();
    if req.method() == Method::Options { return cors(&env, &req, Response::empty()); }
    match (req.method(), path.as_str()) {
        (Method::Get, "/") => Response::ok("Lão Gà Khô đang trực."),
        (Method::Post, "/zalo") => {
            let key = secret(&env, "ZALO_SECRET");
            if key.len() < 8 || req.headers().get("X-Bot-Api-Secret-Token")?.as_deref() != Some(&key) { return Response::error("không hợp lệ", 403); }
            let v: Value = req.json().await.unwrap_or(Value::Null);
            // Trả lời Zalo ngay, nghĩ sau.
            ctx.wait_until(async move { if let Err(e) = incoming(&env, v).await { console_error!("zalo {e}"); } });
            Response::from_json(&json!({"message": "Success"}))
        }
        (Method::Post, "/gio") => {
            let key = secret(&env, "ZALO_SECRET");
            if key.len() < 8 || req.headers().get("X-Bot-Api-Secret-Token")?.as_deref() != Some(&key) { return Response::error("không hợp lệ", 403); }
            rounds(&env).await?;
            Response::ok("xong")
        }
        // Thử giọng của lão mà không lưu và không nhắn cho ai.
        (Method::Post, "/thu") => {
            let key = secret(&env, "ZALO_SECRET");
            if key.len() < 8 || req.headers().get("X-Bot-Api-Secret-Token")?.as_deref() != Some(&key) { return Response::error("không hợp lệ", 403); }
            let b: Chat = req.json().await?;
            let r = teacher::report(&Progress::default(), now(), ZONE);
            if !b.image.is_empty() {
                let words = words_of(&b.words);
                let list = format!("Từ phải viết: {}.", words.iter().map(|w| format!("{} ({}, {})", w.zh, w.py, w.vi)).collect::<Vec<_>>().join("; "));
                let said = think(&env, MARK, &list, &[], vec![json!({"inlineData": {"mimeType": "image/jpeg", "data": b.image}}), json!({"text": "Chấm bài viết tay trong ảnh này."})]).await;
                return Response::from_json(&json!({"ask": "ảnh", "said": said}));
            }
            if exam::wants(&b.text).is_none() && command::may_be_command(&b.text) {
                let quick = command::quick(&b.text);
                let mut p = Progress::default();
                let _ = command::set_plan(&mut p, 1, 3, 20, now(), ZONE);
                let c = if quick != [Cmd::Undo] { orders(think(&env, ORDER, &format!("TÌNH HÌNH: {}Có một bài giao đang chờ, hạn 22:00 hôm nay.\n", command::summary(&p, now(), ZONE)), &[Msg { who: "s".into(), text: b.text.clone(), t: 0.0 }], vec![]).await) } else { quick };
                if !c.is_empty() { return Response::from_json(&json!({"ask": "lệnh", "said": command::encode(&c)})); }
            }
            if let Some(w) = exam::wants(&b.text) {
                let topic = match &w.topic { Some(t) => choose(&env, t).await, None => vec![] };
                let picked = topic.iter().map(|w| w.zh).collect::<Vec<_>>().join(" ");
                let made = exam::settle(&w, &exam::Now { lesson: r.lesson, volume: r.volume, known: vec![], weak: vec![], topic, last: None, seed: 1 });
                return Response::from_json(&json!({"ask": "đề", "said": match made { Ok(e) => format!("{}\n{}\n{picked}", exam::handing(&w, &e, roll()), e.encode()), Err(x) => x }}));
            }
            let ask = wants_task(&b.text);
            let brief = if ask || teacher::asks_about_study(&b.text) { teacher::brief(&r) } else { teacher::level(&r) };
            let said = think(&env, if ask { GIVE } else { CHAT }, &brief, &b.before.iter().chain([&b.text]).enumerate().map(|(i, x)| Msg { who: if i % 2 == 0 { "s" } else { "t" }.into(), text: x.clone(), t: 0.0 }).collect::<Vec<_>>(), vec![]).await;
            Response::from_json(&json!({"ask": ask, "said": said}))
        }
        (Method::Post, "/noi-zalo") => {
            let key = secret(&env, "ZALO_SECRET");
            if key.len() < 8 || req.headers().get("X-Bot-Api-Secret-Token")?.as_deref() != Some(&key) { return Response::error("không hợp lệ", 403); }
            let url = format!("{}/zalo", req.url()?.origin().ascii_serialization());
            Response::from_json(&json!({"bot": zalo(&env, "getMe", json!({})).await?, "webhook": zalo(&env, "setWebhook", json!({"url": url, "secret_token": key})).await?}))
        }
        (Method::Post, "/sync" | "/chat" | "/anh") => {
            let done = async {
                let Some(uid) = who(&req, &env).await? else { return Response::error("chưa đăng nhập", 401) };
                let mine = if path == "/sync" { let b: Sync = req.json().await?; if b.progress.len() > 400_000 { return Response::error("quá lớn", 413); } sync(&env, &uid, &b.progress).await?; b.progress }
                else if path == "/anh" {
                    let b: Photo = req.json().await?;
                    if b.image.len() > 6_000_000 || b.progress.len() > 400_000 { return Response::error("quá lớn", 413); }
                    if b.image.len() < 1000 || !b.image.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'=')) { return Response::error("không phải ảnh", 400); }
                    if !b.progress.is_empty() { absorb(&env, &uid, &b.progress).await?; }
                    let l = learner(&env, &uid).await?;
                    let note: String = b.note.trim().chars().take(300).collect();
                    photo(&env, &Learner { chat: None, ..l }, json!({"inlineData": {"mimeType": "image/jpeg", "data": b.image}}), &note).await?;
                    b.progress
                } else {
                    let b: Chat = req.json().await?;
                    let text: String = b.text.trim().chars().take(1500).collect();
                    // Lệnh phải dựa trên tiến trình mới nhất của máy đang chat.
                    if !b.progress.is_empty() && b.progress.len() < 400_000 { sync(&env, &uid, &b.progress).await?; }
                    if !text.is_empty() { let l = learner(&env, &uid).await?; answer(&env, &Learner { chat: None, ..l }, &text, vec![]).await?; }
                    b.progress
                };
                Response::from_json(&state(&env, &uid, &mine).await?)
            }.await;
            cors(&env, &req, done)
        }
        _ => Response::error("không có", 404),
    }
}

/// Một tin nhắn tới từ Zalo.
async fn incoming(env: &Env, v: Value) -> Result<()> {
    let m = &v["message"];
    let Some(chat) = m["chat"]["id"].as_str().filter(|_| m["chat"]["chat_type"] == "PRIVATE" && m["from"]["is_bot"] != true) else { return Ok(()) };
    let text = m["text"].as_str().or(m["caption"].as_str()).unwrap_or("").trim().to_string();
    let known: Option<Learner> = first(env, "SELECT uid, chat, code, progress, slot, surprise, undo FROM learner WHERE chat = ?", &[s(chat)]).await?;
    // Sáu chữ số là mã nối tài khoản, lấy ở trang Lão Gà Khô.
    let code: String = text.chars().filter(char::is_ascii_digit).collect();
    if code.len() == 6 {
        if let Some(l) = first::<Learner>(env, "SELECT uid, chat, code, progress, slot, surprise, undo FROM learner WHERE code = ?", &[s(&code)]).await? {
            run(env, "UPDATE learner SET chat = NULL WHERE chat = ?", &[s(chat)]).await?;
            // Đổi mã ngay, để mã cũ lộ ra cũng không dùng lại được.
            let fresh = format!("{:06}", (js_sys::Math::random() * 1e6) as u32);
            run(env, "UPDATE learner SET chat = ?, code = ? WHERE uid = ?", &[s(chat), s(&fresh), s(&l.uid)]).await?;
            let l = Learner { chat: Some(chat.into()), ..l };
            let r = teacher::report(&Progress::decode(&l.progress), now(), ZONE);
            return speak(env, &l, &format!("Nối xong rồi. Từ giờ lão nhắn ở đây.\n\n{}", teacher::message(&r, Moment::Morning, None).replace("早上好", "你好"))).await;
        }
    }
    let Some(l) = known else {
        zalo(env, "sendMessage", json!({"chat_id": chat, "text": format!("Chào bạn. Lão chưa biết bạn là ai. Mở {} , đăng nhập, rồi gửi cho lão mã 6 số ở đó nhé.", where_to(env))})).await?;
        return Ok(());
    };
    let file = |uri: &Value, mime: &str| uri.as_str().map(|u| json!({"fileData": {"fileUri": u, "mimeType": mime}}));
    let (said, extra) = match v["event_name"].as_str().unwrap_or("") {
        "message.image.received" => {
            let sent = match m["photo_url"].as_str() { Some(u) => match futures_util::future::select(std::pin::pin!(fetch_image(u)), std::pin::pin!(Delay::from(std::time::Duration::from_secs(7)))).await { futures_util::future::Either::Left((x, _)) => x, _ => None }, None => None }.or_else(|| file(&m["photo_url"], "image/jpeg"));
            return match sent { Some(x) => photo(env, &l, x, &text).await, None => speak(env, &l, "Lão không mở được ảnh đó. Gửi lại giúp lão.").await };
        }
        "message.voice.received" => ("(gửi một đoạn tiếng nói)".to_string(), file(&m["voice_url"], "audio/aac").map(|f| vec![f, json!({"text": "(Hệ thống: học viên gửi giọng đọc. Ghi lại câu nghe được, nhận xét thanh điệu và âm khó, chỉ một hai chỗ cần sửa nhất.)"})])),
        "message.text.received" if !text.is_empty() => (text, None),
        _ => return speak(env, &l, "Lão chỉ đọc được chữ, ảnh và tin thoại thôi. Bạn chụp vở hoặc gõ câu hỏi cho lão nhé.").await,
    };
    answer(env, &l, &said, extra.unwrap_or_default()).await
}

#[event(scheduled)]
async fn hourly(_: ScheduledEvent, env: Env, _: ScheduleContext) {
    let done = async {
        let Ok(me) = env.service("SELF") else { return rounds(&env).await };
        let h = Headers::new();
        h.set("X-Bot-Api-Secret-Token", &secret(&env, "ZALO_SECRET"))?;
        let mut init = RequestInit::new();
        init.with_method(Method::Post).with_headers(h);
        let r = me.fetch_request(Request::new_with_init("https://lao-ga-kho/gio", &init)?).await?;
        if r.status_code() == 200 { Ok(()) } else { Err(Error::RustError(format!("mã {}", r.status_code()))) }
    }.await;
    if let Err(e) = done { console_error!("theo giờ {e}"); }
}
