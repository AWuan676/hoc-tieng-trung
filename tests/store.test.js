// Chạy: node --test tests/
const { test } = require("node:test"), assert = require("node:assert"), vm = require("node:vm"), fs = require("node:fs");
const code = fs.readFileSync(__dirname + "/../js/store.js", "utf8");
const tick = () => new Promise(r => setTimeout(r, 5));

function cloud() {
  const docs = {};
  return { docs, fail: false };
}
function browser(server, disk = {}) {
  let authCb, snapCb, uid; const persisted = [];
  const doc = id => ({
    async set(d) { if (server.fail) throw new Error("mất mạng"); server.docs[id] = { words: { ...server.docs[id]?.words, ...structuredClone(d.words) } }; },
    onSnapshot(cb) { snapCb = () => cb({ metadata: {}, data: () => structuredClone(server.docs[id]) }); queueMicrotask(snapCb); return () => { snapCb = null; }; }
  });
  const auth = () => ({ setPersistence: async p => persisted.push(p), onAuthStateChanged: cb => { authCb = cb; cb(null); } });
  auth.Auth = { Persistence: { LOCAL: "local" } };
  const window = { FIREBASE_CONFIG: { apiKey: "x" } };
  const firebase = window.firebase = { initializeApp() {}, auth, firestore: () => ({ collection: () => ({ doc }) }) };
  vm.runInNewContext(code, { window, firebase, navigator: {}, addEventListener() {}, console, Date,
    localStorage: { getItem: k => disk[k] ?? null, setItem: (k, v) => { disk[k] = v; }, removeItem: k => { delete disk[k]; } } });
  return { Store: window.Store, disk, persisted, login: id => authCb({ uid: id }), logout: () => authCb(null), snap: () => snapCb() };
}

test("học trước khi đăng nhập được gộp vào tài khoản và đưa lên mây", async () => {
  const s = cloud(), b = browser(s);
  b.Store.mark("你好", true);
  await b.Store.start(); assert.deepEqual(b.persisted, ["local"]);
  b.login("A"); await tick();
  assert.equal(s.docs.A.words["你好"].level, 1);
  assert.equal(b.Store.status, "saved");
  assert.equal(b.disk["hoc-tieng-trung:guest"], undefined);
});
test("máy thứ hai nhận tiến trình, bản học mới hơn được giữ", async () => {
  const s = cloud(); s.docs.A = { words: { 我: { level: 3, due: 9, t: 100 }, 你: { level: 1, due: 9, t: 100 } } };
  const b = browser(s, { "hoc-tieng-trung:A": JSON.stringify({ 我: { level: 1, due: 5, t: 50 }, 你: { level: 2, due: 9, t: 200 } }) });
  await b.Store.start(); b.login("A"); await tick();
  assert.equal(b.Store.words["我"].level, 3); assert.equal(b.Store.words["你"].level, 2);
  assert.equal(s.docs.A.words["你"].level, 2);
});
test("mất mạng không mất dữ liệu, lần đăng nhập sau gửi lại", async () => {
  const s = cloud(), b = browser(s);
  await b.Store.start(); b.login("A"); await tick();
  s.fail = true; b.Store.mark("水", true); await tick();
  assert.equal(b.Store.status, "error"); assert.equal(s.docs.A?.words?.["水"], undefined);
  s.fail = false; const c = browser(s, b.disk); await c.Store.start(); c.login("A"); await tick();
  assert.equal(s.docs.A.words["水"].level, 1);
});
test("hai tài khoản trên cùng máy không lẫn nhau", async () => {
  const s = cloud(), b = browser(s);
  await b.Store.start(); b.login("A"); await tick(); b.Store.mark("茶", true); await tick();
  b.logout(); assert.equal(Object.keys(b.Store.words).length, 0);
  b.login("B"); await tick(); assert.equal(Object.keys(b.Store.words).length, 0); assert.equal(s.docs.B, undefined);
});
