//! Lão Gà Khô: máy chủ nhỏ trên Cloudflare Workers. Giữ khóa AI và khóa Zalo, tự nhắn đúng giờ, giao bài và chấm bài.
//! Chỉ lưu tiến trình học và tin nhắn; không lưu tên hay email, và không gửi hai thứ đó cho AI.
use hoc_core::{progress::Progress, teacher::{self, Moment, Report}, words::{Word, book}};
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{wasm_bindgen::JsValue, *};

const ZONE: f64 = 7.0 * 3_600_000.0;
const DAY: f64 = 86_400_000.0;
/// Số lần hỏi AI mỗi người mỗi ngày, để một người không dùng hết phần của người kia.
const ASKS: u32 = 60;

#[derive(Deserialize, Clone)]
struct Learner { uid: String, chat: Option<String>, code: String, progress: String, slot: String }
#[derive(Deserialize)]
struct Msg { who: String, text: String, t: f64 }
#[derive(Deserialize)]
struct Homework { id: f64, made: f64, words: String }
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
    if let Some(l) = first::<Learner>(env, "SELECT uid, chat, code, progress, slot FROM learner WHERE uid = ?", &[s(uid)]).await? { return Ok(l); }
    let code = format!("{:06}", (js_sys::Math::random() * 1e6) as u32);
    run(env, "INSERT OR IGNORE INTO learner (uid, code) VALUES (?, ?)", &[s(uid), s(&code)]).await?;
    say(env, uid, "t", "你好！Lão Gà Khô đây. Từ giờ lão xem tiến độ mỗi ngày, nhắc bạn đúng giờ và giao bài theo đúng chỗ bạn hay sai. Có gì chưa hiểu cứ hỏi lão.").await?;
    first::<Learner>(env, "SELECT uid, chat, code, progress, slot FROM learner WHERE uid = ?", &[s(uid)]).await?.ok_or_else(|| Error::RustError("không tạo được người học".into()))
}
async fn say(env: &Env, uid: &str, who: &str, text: &str) -> Result<()> { run(env, "INSERT INTO msg (uid, who, text, t) VALUES (?, ?, ?, ?)", &[s(uid), s(who), s(text), n(now())]).await }
async fn pending(env: &Env, uid: &str) -> Result<Option<Homework>> { first(env, "SELECT id, made, words FROM task WHERE uid = ? AND done IS NULL ORDER BY id DESC LIMIT 1", &[s(uid)]).await }
fn words_of(list: &str) -> Vec<&'static Word> { list.split(' ').filter_map(|w| book().find(w)).collect() }
fn title(w: &[&Word]) -> String { format!("{} từ: {}", w.len(), w.iter().map(|w| w.zh).collect::<Vec<_>>().join(" ")) }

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
        let short: String = text.chars().take(1900).collect();
        zalo(env, "sendMessage", json!({"chat_id": chat, "text": short, "parse_mode": "markdown"})).await?;
    }
    Ok(())
}

// ---------- AI ----------
const VOICE: &str = "Bạn là Lão Gà Khô, ông lão dạy tiếng Trung cho người Việt theo giáo trình New HSK Course 1, 2, 3. Xưng \"lão\", gọi học viên là \"bạn\". Không tự gọi mình là thầy hay lão sư.\n\
LUẬT DẠY, luôn theo:\n\
1. Học viên hỏi gì về tiếng Trung thì trả lời đầy đủ ngay, kể cả khi vượt bài đang học. Không bao giờ chê câu hỏi, không bảo để học sau.\n\
2. Giải thích ngắn, rõ, rồi cho một hai câu ví dụ gồm chữ Hán, pinyin và nghĩa. So sánh hai từ thì nói điểm khác nhau chính trước.\n\
3. Chỉ dùng số liệu trong HỒ SƠ, không bịa tiến độ. Không chắc thì nói không chắc.\n\
4. Viết tiếng Việt, như tin nhắn Zalo, tối đa 120 từ, không bảng, không tiêu đề. Chỉ nói chuyện học tiếng Trung; bị hỏi chuyện khác thì kéo về bài học.\n\
5. Chỉ khi học viên xin bài tập, thêm một dòng cuối đúng dạng [[GIAO: 词, 词, 词]] với 4 tới 8 từ có trong hồ sơ. Hệ thống tự ra đề từ dòng đó, đừng tự viết câu hỏi. Không xin thì không thêm dòng này.\n\
GIỌNG: khô khan, tỉnh bơ, hài kiểu ông già, thương học trò. Mỗi tin nhiều nhất một câu đùa, đùa về chuyện gà, chuyện lười, chuyện trễ hạn; ấm, không gắt. Cấm nói nặng: cút, khôn hồn, cạp đất, ngu, dốt, lười thây, đòi hỏi, bày đặt. Học viên than lười hay mệt thì thông cảm một câu rồi đề nghị việc nhỏ nhất.\n\
VÍ DỤ. Học viên: 不 với 没 khác gì lão? Lão: Hỏi trúng chỗ ai cũng vấp. 不 phủ định chuyện hiện tại, tương lai, thói quen: 我不喝茶 (wǒ bù hē chá, tôi không uống trà). 没 phủ định chuyện đã qua: 我没喝茶 (wǒ méi hē chá, tôi chưa uống trà). Nhớ thế này: 不 là không muốn, 没 là chưa có. Lão không uống trà vì lão đã khô sẵn rồi.\n\
Học viên: hôm nay em lười quá. Lão: Ừ, gà cũng có ngày không muốn gáy. Hôm nay làm đúng một việc thôi: ôn 5 từ, mất ba phút. Xong thì đi ngủ, lão không nói gì nữa.";

/// Hỏi AI; `None` nếu chưa có khóa, hết lượt, hoặc mọi model đều bận.
async fn think(env: &Env, brief: &str, talk: &[Msg], parts: Vec<Value>) -> Option<String> {
    let key = secret(env, "GEMINI_KEY");
    if key.is_empty() { return None; }
    let base = if var(env, "GEMINI").is_empty() { "https://generativelanguage.googleapis.com".into() } else { var(env, "GEMINI") };
    let mut contents: Vec<Value> = vec![];
    for m in talk {
        let role = if m.who == "t" { "model" } else { "user" };
        // API cần hai vai xen kẽ, và bắt đầu bằng người học.
        match contents.last_mut() {
            Some(c) if c["role"] == role => if let Some(p) = c["parts"].as_array_mut() { p.push(json!({"text": m.text})) },
            None if role == "model" => {}
            _ => contents.push(json!({"role": role, "parts": [{"text": m.text}]})),
        }
    }
    match contents.last_mut() { Some(c) if c["role"] == "user" => if let Some(p) = c["parts"].as_array_mut() { p.extend(parts) }, _ => contents.push(json!({"role": "user", "parts": parts})) }
    let body = json!({"systemInstruction": {"parts": [{"text": format!("{VOICE}\n\nHỒ SƠ:\n{brief}")}]}, "contents": contents, "generationConfig": {"maxOutputTokens": 1200}});
    for model in var(env, "MODELS").split(',').map(str::trim).filter(|m| !m.is_empty()) {
        // Model quá tải có khi treo cả phút; chờ ngắn rồi hỏi model khác, vì Cloudflare chỉ cho nghĩ 30 giây sau khi trả lời Zalo.
        let url = format!("{base}/v1beta/models/{model}:generateContent");
        let head = [("x-goog-api-key", key.as_str())];
        let asked = std::pin::pin!(call(Method::Post, &url, &head, Some(&body)));
        let limit = std::pin::pin!(Delay::from(std::time::Duration::from_secs(9)));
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
async fn assign(env: &Env, uid: &str, words: &[&Word]) -> Result<()> {
    if words.is_empty() { return Ok(()); }
    run(env, "DELETE FROM task WHERE uid = ? AND done IS NULL", &[s(uid)]).await?;
    let list = words.iter().map(|w| w.zh).collect::<Vec<_>>().join(" ");
    run(env, "INSERT INTO task (uid, made, words) VALUES (?, ?, ?)", &[s(uid), n(now()), s(&list)]).await
}
fn where_to(env: &Env) -> String { format!("{}/hoc-tieng-trung/#/lao-ga-kho", var(env, "SITE")) }

/// Trả lời một tin của học viên. `extra` là ảnh hay tiếng nói gửi kèm.
fn wants_task(t: &str) -> bool {
    let t = t.to_lowercase();
    t.contains("bài") && ["cho em", "cho tôi", "cho mình", "cho tớ", "cho bài", "giao", "xin", "thêm bài", "bài tập"].iter().any(|k| t.contains(k))
}
async fn answer(env: &Env, l: &Learner, text_in: &str, extra: Vec<Value>) -> Result<()> {
    say(env, &l.uid, "s", text_in).await?;
    if let Some(chat) = &l.chat { let _ = zalo(env, "sendChatAction", json!({"chat_id": chat, "action": "typing"})).await; }
    let p = Progress::decode(&l.progress);
    let r = teacher::report(&p, now(), ZONE);
    let reply = if may_ask(env, &l.uid).await? { let talk = history(env, &l.uid, 14).await?; think(env, &facts(env, l, &r).await?, &talk, extra).await } else { None };
    let Some(reply) = reply else {
        let words = teacher::pick(&p, &r, now(), 8);
        let more = if !words.is_empty() && pending(env, &l.uid).await?.is_none() { assign(env, &l.uid, &words).await?; format!(" Trong lúc chờ, lão giao bài này: {}. Làm ở {}", title(&words), where_to(env)) } else { String::new() };
        return speak(env, l, &format!("Hôm nay lão hết lượt trả lời rồi, mai bạn hỏi lại nhé. Từ nào chưa rõ thì tra ở mục Tra từ, có giải thích sẵn.{more}")).await;
    };
    let (mut text, mut words) = teacher::orders(&reply);
    // Model nhỏ hay quên dòng giao bài; học viên đã xin thì vẫn phải có bài.
    if words.is_empty() && wants_task(text_in) && pending(env, &l.uid).await?.is_none() {
        let n = if text_in.contains("ngắn") { 5 } else { 8 };
        words = teacher::pick(&p, &r, now(), n);
        // Người mới chưa học từ nào thì lấy từ của bài đang tới lượt.
        if words.is_empty() { words = book().of(r.lesson.unwrap_or(1)).iter().take(n).collect(); }
    }
    if !words.is_empty() { assign(env, &l.uid, &words).await?; text += &format!("\n\nBài lão giao: {}. Làm ở {}", title(&words), where_to(env)); }
    speak(env, l, &text).await
}
async fn facts(env: &Env, l: &Learner, r: &Report) -> Result<String> {
    let mut b = teacher::brief(r);
    if let Some(n) = r.lesson { b += &format!("Từ của bài đang học: {}.\n", book().of(n).iter().map(|w| w.zh).collect::<Vec<_>>().join(" ")); }
    if let Some(t) = pending(env, &l.uid).await? { b += &format!("Bài đã giao, chưa làm: {}.\n", title(&words_of(&t.words))); }
    let hour = ((now() + ZONE) % DAY / 3_600_000.0) as u32;
    Ok(b + &format!("Bây giờ là {hour} giờ ở Việt Nam.\n"))
}

// ---------- Tự nhắn theo giờ ----------
async fn rounds(env: &Env) -> Result<()> {
    let t = now();
    let hour = ((t + ZONE) % DAY / 3_600_000.0) as u32;
    let slot = format!("{:.0}-{hour}", (t + ZONE) / DAY - 0.5);
    let list: Vec<Learner> = all(env, "SELECT uid, chat, code, progress, slot FROM learner", &[]).await?;
    for l in list {
        if l.slot == slot { continue; }
        let p = Progress::decode(&l.progress);
        let r = teacher::report(&p, t, ZONE);
        let Some(m) = teacher::moment(&r, hour) else { continue };
        run(env, "UPDATE learner SET slot = ? WHERE uid = ?", &[s(&slot), s(&l.uid)]).await?;
        // Buổi sáng ra bài mới nếu bài cũ đã xong.
        if m == Moment::Morning && pending(env, &l.uid).await?.is_none() { assign(env, &l.uid, &teacher::pick(&p, &r, t, 8)).await?; }
        let task = pending(env, &l.uid).await?.map(|t| title(&words_of(&t.words)));
        let ask = match m {
            Moment::Morning => "(Hệ thống: buổi sáng. Hãy chủ động nhắn học viên: hôm nay cần làm gì, nhắc bài đã giao nếu có, thêm một từ để nhớ. Tối đa 70 từ.)",
            Moment::Noon => "(Hệ thống: buổi trưa, học viên đang trễ hạn và hôm nay chưa học. Hãy chủ động nhắn thúc giục, đề nghị một việc làm được trong 15 phút. Tối đa 50 từ.)",
            Moment::Evening => "(Hệ thống: tới giờ học buổi tối. Nếu hôm nay đã học thì khen cụ thể và nói việc tiếp theo; nếu chưa thì nhắc học ngay. Tối đa 70 từ.)",
        };
        let said = think(env, &facts(env, &l, &r).await?, &history(env, &l.uid, 6).await?, vec![json!({"text": ask})]).await;
        let text = said.map(|x| teacher::orders(&x).0).filter(|x| !x.is_empty()).unwrap_or_else(|| teacher::message(&r, m, task.as_deref()));
        let link = if task.is_some() { format!("\n\nLàm bài: {}", where_to(env)) } else { String::new() };
        if let Err(e) = speak(env, &l, &(text + &link)).await { console_error!("nhắn {e}"); }
    }
    // Tin cũ hơn ba tháng thì bỏ.
    run(env, "DELETE FROM msg WHERE t < ?", &[n(t - 90.0 * DAY)]).await
}

// ---------- Web gọi tới ----------
#[derive(Deserialize)]
struct Sync { progress: String }
#[derive(Deserialize)]
struct Chat { text: String }

async fn state(env: &Env, uid: &str) -> Result<Value> {
    let l = learner(env, uid).await?;
    let msgs: Vec<Value> = history(env, uid, 60).await?.into_iter().map(|m| json!({"who": m.who, "text": m.text, "t": m.t})).collect();
    let task = pending(env, uid).await?.map(|t| json!({"id": t.id, "made": t.made, "words": t.words}));
    Ok(json!({"msgs": msgs, "task": task, "zalo": l.chat.is_some(), "code": l.code, "bot": var(env, "BOT"), "ai": !secret(env, "GEMINI_KEY").is_empty()}))
}
/// Nhận tiến trình mới; bài giao vừa nộp thì chấm và nhận xét.
async fn sync(env: &Env, uid: &str, progress: &str) -> Result<()> {
    learner(env, uid).await?;
    run(env, "UPDATE learner SET progress = ?, seen = ? WHERE uid = ?", &[s(progress), n(now()), s(uid)]).await?;
    let Some(t) = pending(env, uid).await? else { return Ok(()) };
    let p = Progress::decode(progress);
    let Some(done) = p.note(&format!("@g{}", t.id)).map(String::from) else { return Ok(()) };
    run(env, "UPDATE task SET done = ? WHERE id = ? AND done IS NULL", &[s(&done), n(t.id)]).await?;
    let mut f = done.split('|');
    let (good, size) = f.next().and_then(|x| x.split_once('/')).map_or((0, 1), |(a, b)| (a.parse().unwrap_or(0), b.parse().unwrap_or(1)));
    let missed = words_of(f.next().unwrap_or(""));
    let l = learner(env, uid).await?;
    speak(env, &l, &teacher::verdict(good, size, &missed)).await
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
        (Method::Post, "/noi-zalo") => {
            let key = secret(&env, "ZALO_SECRET");
            if key.len() < 8 || req.headers().get("X-Bot-Api-Secret-Token")?.as_deref() != Some(&key) { return Response::error("không hợp lệ", 403); }
            let url = format!("{}/zalo", req.url()?.origin().ascii_serialization());
            Response::from_json(&json!({"bot": zalo(&env, "getMe", json!({})).await?, "webhook": zalo(&env, "setWebhook", json!({"url": url, "secret_token": key})).await?}))
        }
        (Method::Post, "/sync" | "/chat") => {
            let done = async {
                let Some(uid) = who(&req, &env).await? else { return Response::error("chưa đăng nhập", 401) };
                if path == "/sync" { let b: Sync = req.json().await?; if b.progress.len() > 400_000 { return Response::error("quá lớn", 413); } sync(&env, &uid, &b.progress).await?; }
                else {
                    let b: Chat = req.json().await?;
                    let text: String = b.text.trim().chars().take(1500).collect();
                    if !text.is_empty() { let l = learner(&env, &uid).await?; answer(&env, &Learner { chat: None, ..l }, &text, vec![]).await?; }
                }
                Response::from_json(&state(&env, &uid).await?)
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
    let known: Option<Learner> = first(env, "SELECT uid, chat, code, progress, slot FROM learner WHERE chat = ?", &[s(chat)]).await?;
    // Sáu chữ số là mã nối tài khoản, lấy ở trang Lão Gà Khô.
    let code: String = text.chars().filter(char::is_ascii_digit).collect();
    if code.len() == 6 {
        if let Some(l) = first::<Learner>(env, "SELECT uid, chat, code, progress, slot FROM learner WHERE code = ?", &[s(&code)]).await? {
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
        "message.image.received" => (format!("(gửi một ảnh) {text}"), file(&m["photo_url"], "image/jpeg").map(|f| vec![f, json!({"text": "(Hệ thống: nếu là ảnh vở viết chữ Hán, hãy xem từng chữ: chữ nào sai nét, thiếu nét, lệch bộ thì chỉ ra và nói cách sửa; chữ đẹp thì khen. Không đọc được thì nói thẳng và xin ảnh rõ hơn.)"})])),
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
