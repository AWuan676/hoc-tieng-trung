// Tiến trình học: luôn lưu trên trình duyệt; khi đăng nhập Google thì đồng bộ thêm lên Firestore.
// Mỗi từ lưu { level, due, t }. Khi hai máy khác nhau, bản có t (thời điểm học) mới hơn được giữ.
(() => {
  const PREFIX = "hoc-tieng-trung:";
  const DAYS = [1, 3, 7, 14, 30];
  const listeners = [];
  let owner = "guest", words = read("guest");
  let user = null, status = window.FIREBASE_CONFIG ? "loading" : "off";
  let doc = null, stopSnapshot = null;

  function clean(map) {
    const out = {};
    for (const [zh, r] of Object.entries(map || {}))
      if (r && Number.isFinite(r.level) && Number.isFinite(r.due) && Number.isFinite(r.t)) out[zh] = { level: r.level, due: r.due, t: r.t };
    return out;
  }
  function read(who) { try { return clean(JSON.parse(localStorage.getItem(PREFIX + who))); } catch { return {}; } }
  function write() { try { localStorage.setItem(PREFIX + owner, JSON.stringify(words)); return true; } catch { return false; } }
  function emit() { listeners.forEach(f => f()); }
  function setStatus(s) { status = s; emit(); }
  function newer(a, b) { return Object.fromEntries(Object.entries(a).filter(([zh, r]) => !b[zh] || r.t > b[zh].t)); }

  async function push(changes) {
    if (!doc || !Object.keys(changes).length) return;
    const target = doc;
    setStatus("saving");
    try { await target.set({ words: changes }, { merge: true }); if (doc === target) setStatus("saved"); }
    catch { if (doc === target) setStatus("error"); }
  }

  function mark(zh, remembered) {
    const level = remembered ? Math.min((words[zh]?.level || 0) + 1, DAYS.length) : 0;
    const now = Date.now();
    words[zh] = { level, due: remembered ? now + DAYS[level - 1] * 864e5 : now, t: now };
    write(); emit(); push({ [zh]: words[zh] });
  }

  function onUser(u) {
    stopSnapshot?.(); stopSnapshot = null; doc = null; user = u;
    if (!u) { owner = "guest"; words = read("guest"); return setStatus("ready"); }
    // Gộp phần đã học trước khi đăng nhập vào tài khoản.
    const guest = read("guest");
    owner = u.uid; words = read(owner);
    Object.assign(words, newer(guest, words));
    if (write()) localStorage.removeItem(PREFIX + "guest");
    doc = firebase.firestore().collection("progress").doc(u.uid);
    setStatus("saving");
    stopSnapshot = doc.onSnapshot(snap => {
      if (snap.metadata.hasPendingWrites || snap.metadata.fromCache) return;
      const remote = clean(snap.data()?.words);
      Object.assign(words, newer(remote, words));
      write();
      const missing = newer(words, remote);
      if (Object.keys(missing).length) push(missing); else setStatus("saved");
    }, () => setStatus("error"));
  }

  const load = src => new Promise((ok, no) => { const s = document.createElement("script"); s.src = src; s.onload = ok; s.onerror = no; document.head.append(s); });
  async function start() {
    if (!window.FIREBASE_CONFIG) return;
    try {
      const base = "https://www.gstatic.com/firebasejs/12.8.0/firebase-";
      if (!window.firebase) { await load(base + "app-compat.js"); await Promise.all([load(base + "auth-compat.js"), load(base + "firestore-compat.js")]); }
      firebase.initializeApp(window.FIREBASE_CONFIG);
      // LOCAL: giữ đăng nhập cả khi đóng trình duyệt, cho tới khi bấm Đăng xuất.
      await firebase.auth().setPersistence(firebase.auth.Auth.Persistence.LOCAL);
      firebase.auth().onAuthStateChanged(onUser);
    } catch { setStatus("unavailable"); }
  }

  window.Store = {
    get words() { return words; }, get user() { return user; }, get status() { return status; },
    mark, onChange: f => listeners.push(f), start,
    login: () => firebase.auth().signInWithPopup(new firebase.auth.GoogleAuthProvider()),
    logout: () => firebase.auth().signOut()
  };
  addEventListener("storage", e => { if (e.key === PREFIX + owner) { words = read(owner); emit(); } });
  navigator.storage?.persist?.();
})();
