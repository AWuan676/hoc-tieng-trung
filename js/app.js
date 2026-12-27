const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const view = $("#view");
const NUM = ["", "一", "二", "三", "四", "五", "六", "七", "八", "九", "十", "十一", "十二", "十三", "十四", "十五"];
const byLesson = LESSONS.map((_, i) => WORDS.filter(w => w.lesson === i + 1));
const tile = n => `assets/scroll-${String(n).padStart(2, "0")}.webp`;
const shuffle = a => { a = [...a]; for (let i = a.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [a[i], a[j]] = [a[j], a[i]]; } return a; };
const zh = (t, cls = "") => `<span class="zh ${cls}" lang="zh-CN">${t}</span>`;

const rec = w => Store.words[w.zh];
const known = w => rec(w)?.level > 0;
const isDue = w => rec(w) && rec(w).due <= Date.now();
const learned = n => byLesson[n - 1].filter(known).length;
const nextLesson = () => LESSONS.findIndex((_, i) => learned(i + 1) < byLesson[i].length) + 1;

// ---------- Thông báo, phát âm ----------
function notice(text) { $("#notice").textContent = text; $("#notice").hidden = !text; }
function speak(text) {
  const voices = window.speechSynthesis?.getVoices() || [];
  const voice = voices.find(v => /^zh[-_](CN|Hans)/i.test(v.lang)) || voices.find(v => /^zh[-_]TW/i.test(v.lang));
  if (!voice) return notice("Trình duyệt này chưa có giọng đọc tiếng Trung. Hãy mở trang bằng Microsoft Edge hoặc Chrome để nghe.");
  notice("");
  speechSynthesis.cancel();
  const u = new SpeechSynthesisUtterance(text);
  u.voice = voice; u.lang = voice.lang; u.rate = 0.8;
  speechSynthesis.speak(u);
}
window.speechSynthesis?.getVoices();

// ---------- Lộ trình: tranh cuộn ----------
let shown = Array(16).fill(0); // độ hiện màu đang thấy, để màu loang từ mức cũ lên mức mới
function colours() {
  const next = nextLesson();
  return Array.from({ length: 16 }, (_, i) => i === 0 ? 1 : Math.max(learned(i) / byLesson[i - 1].length, i === next ? .6 : 0));
}
function paint() {
  const c = shown;
  $$(".tile").forEach((el, i) => {
    const edge = j => c[i] ? Math.min(c[j] ?? c[i], c[i]) / c[i] : 0;
    el.style.setProperty("--p", c[i]);
    el.style.setProperty("--l", edge(i - 1));
    el.style.setProperty("--r", edge(i + 1));
  });
}
function home() {
  const total = WORDS.filter(known).length, next = nextLesson(), due = WORDS.filter(isDue).length;
  view.innerHTML = `
    <section class="scroll" tabindex="0" aria-label="Tranh cuộn 15 bài học, cuộn ngang để xem">
      <div class="mount">
        <h1>Mười lăm bài, một bức tranh ngàn dặm</h1>
        <p>Mỗi bài HSK 1 là một chặng trên tranh. Bạn nhớ thêm từ nào, núi sông hiện thêm màu đến đó.</p>
        <p class="total">Đã nhớ <b>${total}</b> trong ${WORDS.length} từ</p>
        <div class="actions">
          ${next ? `<a class="btn light" href="#/bai/${next}/the">${total ? "Học tiếp" : "Bắt đầu"} bài ${next}</a>` : `<a class="btn light" href="#/on-tap">Ôn tập</a>`}
          ${due && next ? `<a class="btn ghost" href="#/on-tap">Ôn ${due} từ</a>` : ""}
        </div>
      </div>
      ${Array.from({ length: 16 }, (_, i) => `<div class="tile">
        <img class="ink" src="${tile(i)}" alt="" width="${i ? 1195 : 750}" height="800" ${i > 1 ? 'loading="lazy"' : ""}>
        <img class="colour" src="${tile(i)}" alt="" width="${i ? 1195 : 750}" height="800" ${i > 1 ? 'loading="lazy"' : ""}>
        ${i ? `<a class="slip" href="#/bai/${i}">${zh(NUM[i])}<span class="slip-name">${LESSONS[i - 1]}</span><span class="slip-count">${learned(i)}/${byLesson[i - 1].length} từ</span></a>` : ""}
      </div>`).join("")}
    </section>
    <section class="index wrap">
      <h2>Tất cả bài học</h2>
      <ol>${LESSONS.map((t, i) => `<li><a href="#/bai/${i + 1}">${zh(NUM[i + 1])}<span>${t}</span><span class="count">${learned(i + 1)}/${byLesson[i].length}</span></a></li>`).join("")}</ol>
    </section>`;
  paint();
  const strip = $(".scroll");
  if (next > 1 && fromLesson) { // vừa học xong thì đưa tới chặng đang học để thấy màu loang ra
    const el = $$(".tile")[next]; strip.scrollLeft = el.offsetLeft - Math.max(0, (strip.clientWidth - el.clientWidth) / 2); }
  shown = colours();
  requestAnimationFrame(() => requestAnimationFrame(paint));
}

// ---------- Danh sách từ ----------
function rows(words) {
  return `<ul class="words">${words.map(w => `<li class="${known(w) ? "known" : ""}">
    ${zh(w.zh, "word")}
    <div class="gloss"><p><b>${w.vi}</b></p><p>${w.py} <span class="hv">${w.hv}</span></p></div>
    <p class="ex">${zh(w.ex)}<span>${w.exVi}</span></p>
    <div class="actions"><button data-say="${w.zh}" aria-label="Nghe ${w.zh}">Nghe</button><a class="btn" href="#/bai/${w.lesson}/viet/${encodeURIComponent(w.zh)}" aria-label="Tập viết ${w.zh}">Viết</a></div>
  </li>`).join("")}</ul>`;
}
view.addEventListener("click", e => { const b = e.target.closest("[data-say]"); if (b) speak(b.dataset.say); });

// ---------- Trang bài học ----------
const MODES = { "": "Từ vựng", the: "Flashcard", viet: "Tập viết", quiz: "Quiz" };
function lesson(n, mode = "", arg) {
  const words = byLesson[n - 1];
  view.innerHTML = `
    <div class="banner ${mode ? "slim" : ""}"><img src="${tile(n)}" alt=""></div>
    <div class="wrap">
      <div class="lesson-head"><h1>${LESSONS[n - 1]}</h1><p>Bài ${n}, ${words.length} từ, đã nhớ ${learned(n)}</p></div>
      <nav class="tabs" aria-label="Cách học">${Object.entries(MODES).map(([k, t]) => `<a href="#/bai/${n}${k && "/" + k}" ${k === mode ? 'aria-current="page"' : ""}>${t}</a>`).join("")}</nav>
      <div id="stage"></div>
      ${mode ? "" : `<p class="pager">${n > 1 ? `<a href="#/bai/${n - 1}">Bài ${n - 1}: ${LESSONS[n - 2]}</a>` : "<span></span>"}${n < 15 ? `<a href="#/bai/${n + 1}">Bài ${n + 1}: ${LESSONS[n]}</a>` : ""}</p>`}
    </div>`;
  const stage = $("#stage");
  if (mode === "the") cards(stage, words.filter(w => !rec(w) || isDue(w)), words, n);
  else if (mode === "viet") write(stage, words, arg);
  else if (mode === "quiz") quiz(stage, words);
  else stage.innerHTML = rows(words);
}

// ---------- Flashcard ----------
function cards(stage, pool, all, n) {
  let queue = shuffle(pool), used = false;
  function draw(flipped) {
    const w = queue[0];
    if (!w) {
      stage.innerHTML = `<div class="done"><h2>${all.length ? "Xong lượt này rồi" : "Chưa có từ nào cần ôn"}</h2>
        <p>${all.length ? "Từ đã nhớ sẽ quay lại sau 1, 3, 7, 14 rồi 30 ngày." : "Học một bài trước, từ đến hạn ôn sẽ xuất hiện ở đây."}</p>
        <div class="actions">${n ? `<a class="btn main" href="#/bai/${n}/quiz">Làm quiz bài này</a>` : `<a class="btn main" href="#/">Về lộ trình</a>`}
        ${all.length ? `<button id="again">Ôn lại từ đầu</button>` : ""}</div></div>`;
      if ($("#again")) $("#again").onclick = () => { queue = shuffle(all); draw(false); };
      return;
    }
    stage.innerHTML = `<p class="left">Còn ${queue.length} thẻ</p>
      <div class="card ${flipped ? "back" : ""}">
        ${zh(w.zh, "glyph n" + w.zh.length)}
        ${flipped ? `<div class="answer"><p class="py">${w.py} <span>${w.hv}</span></p><h2>${w.vi}</h2>
          <p class="sample">${zh(w.ex)}<span>${w.exPy}</span><span>${w.exVi}</span></p></div>` : `<p class="ask">Từ này nghĩa là gì?</p>`}
      </div>
      <div class="actions mid"><button data-say="${w.zh}">Nghe</button>
        ${flipped ? `<button id="no">Chưa nhớ</button><button class="main" id="yes">Đã nhớ</button>` : `<button class="main" id="flip">Xem nghĩa</button>`}</div>`;
    if (flipped) {
      $("#yes").onclick = () => { queue.shift(); Store.mark(w.zh, true); draw(false); };
      $("#no").onclick = () => { queue.push(queue.shift()); Store.mark(w.zh, false); draw(false); };
    } else $("#flip").onclick = () => { used = true; draw(true); };
    if (used) $("#yes, #flip")?.focus({ preventScroll: true });
  }
  draw(false);
}

// ---------- Tập viết ----------
function write(stage, words, pick) {
  let w = words.find(x => x.zh === pick) || words[0], char, run = 0;
  function layout() {
    const chars = [...new Set(w.zh)];
    char = chars[0];
    stage.innerHTML = `<div class="desk">
      <div class="desk-info">
        <label for="pick">Chọn từ</label>
        <select id="pick">${words.map(x => `<option value="${x.zh}" ${x === w ? "selected" : ""}>${x.zh} - ${x.vi}</option>`).join("")}</select>
        <p class="py">${w.py} <span class="hv">${w.hv}</span></p><p>${w.vi}</p>
        ${chars.length > 1 ? `<div class="actions chars">${chars.map(c => `<button data-char="${c}">${zh(c)}</button>`).join("")}</div>` : ""}
        <p id="status" role="status"></p>
        <div class="actions"><button id="demo">Xem thứ tự nét</button><button class="main" id="try">Tự viết</button></div>
      </div><div id="pad"></div></div>`;
    $("#pick").onchange = e => { w = words.find(x => x.zh === e.target.value); layout(); $("#pick").focus(); };
    $$("[data-char]").forEach(b => b.onclick = () => { char = b.dataset.char; start("demo"); });
    $("#demo").onclick = () => start("demo");
    $("#try").onclick = () => start("try");
    start("demo");
  }
  function start(mode) {
    const id = ++run, status = t => { if (id === run && $("#status")) $("#status").textContent = t; };
    $$("[data-char]").forEach(b => b.setAttribute("aria-pressed", b.dataset.char === char));
    const pad = $("#pad"), size = pad.clientWidth;
    pad.innerHTML = "";
    const writer = HanziWriter.create(pad, char, {
      width: size, height: size, padding: size * .07, strokeColor: "#1c211d", outlineColor: "#d3bf90", drawingColor: "#1d4770",
      highlightColor: "#1f6a55", drawingWidth: 18, showCharacter: false, strokeAnimationSpeed: 1.2, delayBetweenStrokes: 220,
      charDataLoader: (c, ok, fail) => fetch(`strokes/${c.codePointAt(0).toString(16)}.json`).then(r => r.ok ? r.json() : Promise.reject(r.status)).then(ok, fail),
      onLoadCharDataError: () => status("Không tải được nét chữ. Kiểm tra mạng rồi bấm lại.")
    });
    if (mode === "demo") { status("Nhìn thứ tự nét, rồi bấm Tự viết."); writer.animateCharacter(); return; }
    status("Viết từng nét bằng chuột hoặc ngón tay.");
    writer.quiz({
      showHintAfterMisses: 2,
      onMistake: () => status("Chưa đúng nét này, thử lại nhé."),
      onCorrectStroke: s => status(s.strokesRemaining ? `Đúng rồi, còn ${s.strokesRemaining} nét.` : "Đúng rồi!"),
      onComplete: s => status(s.totalMistakes ? `Viết xong, sai ${s.totalMistakes} lần. Thử lại để đẹp hơn.` : "Viết xong, không sai nét nào!")
    });
  }
  layout();
}

// ---------- Quiz ----------
function quiz(stage, words) {
  const qs = shuffle(words).slice(0, 10), wrong = [];
  let at = 0;
  function ask() {
    if (at === qs.length) {
      stage.innerHTML = `<div class="done"><h2>Đúng ${qs.length - wrong.length} trong ${qs.length} câu</h2>
        ${wrong.length ? `<p>Những từ nên xem lại:</p>${rows(wrong)}` : "<p>Bạn nhớ rất chắc bài này.</p>"}
        <div class="actions"><button class="main" id="again">Làm bài khác</button></div></div>`;
      $("#again").onclick = () => quiz(stage, words);
      return;
    }
    const w = qs[at], toZh = at % 2 === 1; // xen kẽ: Trung sang Việt, Việt sang Trung
    const opts = shuffle([w, ...shuffle(words.filter(x => x !== w && x.vi !== w.vi)).slice(0, 3)]);
    stage.innerHTML = `<p class="left">Câu ${at + 1} trong ${qs.length}</p>
      <div class="question">${toZh ? `<h2>${w.vi}</h2><p>Chọn chữ Hán đúng</p>` : `<h2>${zh(w.zh)}</h2><p>${w.py}</p>`}</div>
      <div class="options">${opts.map(o => `<button data-zh="${o.zh}">${toZh ? zh(o.zh) : o.vi}</button>`).join("")}</div>
      <p id="status" role="status"></p><div class="actions mid"><button class="main" id="next" hidden>${at + 1 === qs.length ? "Xem kết quả" : "Câu tiếp"}</button></div>`;
    const buttons = $$(".options button");
    buttons.forEach(b => b.onclick = () => {
      const ok = b.dataset.zh === w.zh;
      if (!ok) { wrong.push(w); b.classList.add("wrong"); }
      buttons.forEach(x => { x.disabled = true; if (x.dataset.zh === w.zh) x.classList.add("right"); });
      $("#status").innerHTML = `${ok ? "Chính xác." : "Chưa đúng."} ${zh(w.zh)} ${w.py} (${w.hv}): ${w.vi}`;
      $("#next").hidden = false; $("#next").focus({ preventScroll: true });
    });
    $("#next").onclick = () => { at++; ask(); };
  }
  ask();
}

// ---------- Ôn tập, tra từ ----------
function review() {
  view.innerHTML = `<div class="wrap page"><h1>Ôn tập</h1><div id="stage"></div></div>`;
  cards($("#stage"), WORDS.filter(isDue), WORDS.filter(rec));
}
const plain = s => s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/đ/gi, "d").toLowerCase();
const haystack = WORDS.map(w => plain(`${w.zh} ${w.py} ${w.py.replace(/[\s']/g, "")} ${w.hv} ${w.vi}`));
function search() {
  view.innerHTML = `<div class="wrap page"><h1>Tra từ</h1>
    <label for="q">Chữ Hán, pinyin, âm Hán Việt hoặc nghĩa</label>
    <input id="q" type="search" autocomplete="off" placeholder="Ví dụ: hoc sinh, xuesheng, 学生"><p class="left" id="found" role="status"></p><div id="stage"></div></div>`;
  const run = () => {
    const q = plain($("#q").value.trim()), hits = WORDS.filter((_, i) => haystack[i].includes(q));
    $("#found").textContent = hits.length ? `${hits.length} từ` : "Không có từ này trong HSK 1. Thử gõ ngắn hơn.";
    $("#stage").innerHTML = rows(hits);
  };
  $("#q").oninput = run; run();
}

// ---------- Tài khoản ----------
const STATUS = { saving: "Đang lưu tiến trình", saved: "Tiến trình đã lưu vào tài khoản", error: "Chưa lưu được lên tài khoản. Tiến trình vẫn còn trên máy này và sẽ được gửi lại lần sau." };
function account() {
  const box = $("#account"), u = Store.user, open = $("details", box)?.open;
  if (!u) {
    box.innerHTML = `<button id="login" ${Store.status === "loading" ? "disabled" : ""}>Đăng nhập Google</button>`;
    $("#login").onclick = async () => {
      if (Store.status === "off") return notice("Đăng nhập Google chưa được bật cho trang này. Tiến trình vẫn được lưu trên trình duyệt bạn đang dùng.");
      if (Store.status === "unavailable") return notice("Không kết nối được dịch vụ đăng nhập. Kiểm tra mạng rồi tải lại trang.");
      try { await Store.login(); notice(""); }
      catch (e) {
        if (/popup-closed|cancelled/.test(e.code)) return;
        notice(e.code === "auth/popup-blocked" ? "Trình duyệt đã chặn cửa sổ đăng nhập. Hãy cho phép cửa sổ bật lên rồi bấm lại."
          : e.code === "auth/unauthorized-domain" ? "Tên miền này chưa được cho phép trong Firebase. Thêm nó ở Authentication, Settings, Authorized domains."
          : "Đăng nhập chưa thành công. Hãy thử lại.");
      }
    };
    return;
  }
  box.innerHTML = `<details ${open ? "open" : ""}><summary></summary><div class="menu"><p class="mail"></p><p class="sync"></p><button id="logout">Đăng xuất</button></div></details>`;
  $("summary", box).textContent = (u.displayName || "Tài khoản").split(" ").pop();
  $(".mail", box).textContent = u.email || "";
  $(".sync", box).textContent = STATUS[Store.status] || "";
  $("#logout").onclick = () => Store.logout();
}

// ---------- Điều hướng ----------
let current = "", fromLesson = false;
function route() {
  const [page, a, mode, arg] = location.hash.replace(/^#\/?/, "").split("/").map(decodeURIComponent);
  const n = +a, where = page === "bai" && LESSONS[n - 1] ? "lesson" : page === "on-tap" ? "review" : page === "tra-tu" ? "search" : "home";
  notice(""); fromLesson = current.startsWith("lesson"); current = where + (mode || "");
  $$("[data-nav]").forEach(l => l.dataset.nav === where ? l.setAttribute("aria-current", "page") : l.removeAttribute("aria-current"));
  document.title = (where === "lesson" ? `Bài ${n}: ${LESSONS[n - 1]}` : { home: "Lộ trình", review: "Ôn tập", search: "Tra từ" }[where]) + " - Học tiếng Trung HSK 1";
  ({ home, review, search, lesson: () => lesson(n, MODES[mode] ? mode : "", arg) })[where]();
  scrollTo(0, 0);
}
function badge() { const d = WORDS.filter(isDue).length; $("#due").textContent = d ? ` (${d})` : ""; }
let owner = null;
Store.onChange(() => {
  account(); badge();
  // Vẽ lại trang tổng quan khi dữ liệu tài khoản về; không cắt ngang lúc đang học thẻ, viết hay quiz.
  const sig = JSON.stringify(Store.words);
  if (sig !== owner && (current === "home" || current === "lesson")) { const y = scrollY, x = $(".scroll")?.scrollLeft; route(); scrollTo(0, y); if (x != null) $(".scroll").scrollLeft = x; }
  owner = sig;
});
addEventListener("hashchange", () => { route(); view.focus({ preventScroll: true }); });
owner = JSON.stringify(Store.words);
account(); badge(); route(); Store.start();
