//! Công cụ dựng trang.
//!   cargo xtask build                 biên dịch ra thư mục docs/ (GitHub Pages đọc từ đây)
//!   cargo xtask serve                 mở trang tại http://localhost:5178
//!   cargo xtask strokes <thư mục>     đổi dữ liệu hanzi-writer-data (JSON) sang web/strokes
use std::{collections::BTreeSet, env, error::Error, fs, io::{Read, Write}, net::TcpListener, path::{Path, PathBuf}, process::Command, thread};

type Res<T = ()> = Result<T, Box<dyn Error>>;

fn main() -> Res {
    env::set_current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(".."))?;
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["build"] => build(),
        ["serve"] => serve(),
        ["strokes", dir] => strokes(Path::new(dir)),
        _ => Err("Dùng: cargo xtask build | serve | strokes <thư mục>".into()),
    }
}

fn build() -> Res {
    let ok = Command::new("cargo").args(["build", "--release", "--package", "hoc-web", "--target", "wasm32-unknown-unknown"]).status()?.success();
    if !ok { return Err("biên dịch thất bại".into()); }
    let target = PathBuf::from(env::var("CARGO_TARGET_DIR").unwrap_or("target".into()));
    let out = Path::new("docs");
    if out.exists() { fs::remove_dir_all(out)?; }
    copy(Path::new("web"), out)?;
    wasm_bindgen_cli_support::Bindgen::new()
        .input_path(target.join("wasm32-unknown-unknown/release/hoc_web.wasm"))
        .web(true)?.typescript(false).remove_name_section(true).remove_producers_section(true)
        .out_name("app").generate(out)?;
    // wasm-opt (binaryen) là tùy chọn: có thì gói nhỏ hơn.
    let wasm = out.join("app_bg.wasm");
    if let Ok(tool) = env::var("WASM_OPT") {
        let done = Command::new(tool).args(["-Oz", "--enable-bulk-memory", "--enable-nontrapping-float-to-int", "--enable-sign-ext", "--enable-mutable-globals", "--enable-reference-types", "--enable-multivalue"]).arg(&wasm).arg("-o").arg(&wasm).status()?.success();
        if !done { return Err("wasm-opt thất bại".into()); }
    }
    // Gắn dấu phiên bản để trình duyệt không dùng lẫn file cũ.
    let mut hash = 0xcbf29ce484222325u64;
    for file in ["app_bg.wasm", "app.js", "style.css"] {
        for b in fs::read(out.join(file))? { hash = (hash ^ b as u64).wrapping_mul(0x100000001b3); }
    }
    let page = out.join("index.html");
    fs::write(&page, fs::read_to_string(&page)?.replace("__V__", &format!("{:08x}", hash as u32)))?;
    fs::write(out.join(".nojekyll"), "")?;
    println!("docs/ xong, wasm {} KB", fs::metadata(wasm)?.len() / 1024);
    Ok(())
}

fn copy(from: &Path, to: &Path) -> Res {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let dest = to.join(e.file_name());
        if e.file_type()?.is_dir() { copy(&e.path(), &dest)? } else { fs::copy(e.path(), dest)?; }
    }
    Ok(())
}

fn strokes(dir: &Path) -> Res {
    let chars: BTreeSet<char> = hoc_words().chars().collect();
    let out = Path::new("web/strokes");
    let mut n = 0;
    for c in chars {
        let Ok(text) = fs::read_to_string(dir.join(format!("{c}.json"))) else { return Err(format!("không có dữ liệu nét của {c}").into()) };
        let d: serde_json::Value = serde_json::from_str(&text)?;
        let (outlines, medians) = (d["strokes"].as_array().ok_or("thiếu strokes")?, d["medians"].as_array().ok_or("thiếu medians")?);
        let lines: Vec<String> = outlines.iter().zip(medians).map(|(o, m)| {
            let pts: Vec<String> = m.as_array().into_iter().flatten().map(|p| format!("{},{}", p[0], p[1])).collect();
            format!("{}|{}", o.as_str().unwrap_or_default(), pts.join(" "))
        }).collect();
        fs::write(out.join(format!("{:x}.txt", c as u32)), lines.join("\n"))?;
        n += 1;
    }
    println!("{n} chữ");
    Ok(())
}

fn hoc_words() -> String {
    fs::read_to_string("crates/core/words.txt").unwrap_or_default().lines().filter(|l| !l.starts_with(['#', '@'])).filter_map(|l| l.split('|').next()).collect()
}

fn serve() -> Res {
    let listener = TcpListener::bind("127.0.0.1:5178")?;
    println!("http://localhost:5178");
    for stream in listener.incoming().flatten() {
        thread::spawn(move || { let _ = respond(stream); });
    }
    Ok(())
}

fn respond(mut s: std::net::TcpStream) -> std::io::Result<()> {
    let mut buf = [0; 8192];
    let n = s.read(&mut buf)?;
    let head = String::from_utf8_lossy(&buf[..n]);
    let path = head.split_whitespace().nth(1).unwrap_or("/").split('?').next().unwrap_or("/").trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let file: PathBuf = Path::new("docs").join(path);
    let safe = !path.split(['/', '\\']).any(|p| p == ".." || p.contains(':'));
    let kind = match file.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("wasm") => "application/wasm",
        Some("svg") => "image/svg+xml",
        Some("webp") => "image/webp",
        Some("woff2") => "font/woff2",
        _ => "text/plain; charset=utf-8",
    };
    match fs::read(&file) {
        Ok(body) if safe => {
            write!(s, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len())?;
            s.write_all(&body)
        }
        _ => write!(s, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
    }
}
