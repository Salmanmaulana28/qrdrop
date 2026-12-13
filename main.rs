use axum::{
    extract::{DefaultBodyLimit, Multipart, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Router,
};
use clap::Parser;
use local_ip_address::local_ip;
use qrcode::{render::unicode, QrCode};
use std::{
    env,
    io::Write,
    net::SocketAddr,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
};
use tokio::fs;

#[derive(Parser)]
#[command(
    name = "qrdrop",
    version = "0.2.0",
    about = "AirDrop Lokal via QR Code (Ketik 'qrdrop' untuk terima, 'qrdrop <file>' untuk kirim)"
)]
struct Cli {
    /// File yang ingin dikirim (kosongkan untuk menerima dari HP)
    file: Option<PathBuf>,

    /// Folder penyimpanan saat menerima file (default: ~/Downloads)
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Port server (default: 8080)
    #[arg(short, long, default_value_t = 8080)]
    port: u16,
}

struct AppState {
    target_path: PathBuf,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    let ip = match local_ip() {
        Ok(ip) => ip,
        Err(e) => {
            eprintln!("Error: Gagal mendeteksi IP lokal ({})", e);
            eprintln!("Pastikan laptop terhubung ke Wi-Fi.");
            std::process::exit(1);
        }
    };

    let addr = SocketAddr::new(ip, cli.port);

    match cli.file {
        // --- MODE KIRIM (jika ada argumen file) ---
        Some(file_path) => {
            if !file_path.exists() {
                eprintln!("Error: File '{:?}' tidak ditemukan!", file_path);
                std::process::exit(1);
            }
            if file_path.is_dir() {
                eprintln!("Error: '{:?}' adalah folder. Pilih file spesifik untuk dikirim.", file_path);
                std::process::exit(1);
            }

            let file_name = file_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();

            let url = format!("http://{}:{}", ip, cli.port);
            println!("\n=== AIRDROP LOKAL: KIRIM KE HP ===");
            println!("File : {}", file_name);
            println!("URL  : {}\n", url);

            tampilkan_qrcode(&url);

            let state = Arc::new(AppState {
                target_path: file_path,
            });

            let app = Router::new()
                .route("/", get(halaman_kirim_html))
                .route("/download", get(handle_download))
                .with_state(state);

            let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
            println!("Menunggu HP mengunduh... (Ctrl+C untuk berhenti)");
            axum::serve(listener, app).await.unwrap();
        }

        // --- MODE TERIMA (jika dijalankan tanpa argumen) ---
        None => {
            let output_dir = cli.output.unwrap_or_else(|| {
                env::var("HOME")
                    .map(|h| PathBuf::from(h).join("Downloads"))
                    .unwrap_or_else(|_| PathBuf::from("."))
            });

            if !output_dir.exists() {
                fs::create_dir_all(&output_dir).await.unwrap();
            }

            let url = format!("http://{}:{}", ip, cli.port);
            let display_dir = output_dir
                .canonicalize()
                .unwrap_or_else(|_| output_dir.clone());

            println!("\n=== AIRDROP LOKAL: TERIMA DARI HP ===");
            println!("Simpan ke : {:?}", display_dir);
            println!("URL       : {}\n", url);

            tampilkan_qrcode(&url);

            let state = Arc::new(AppState {
                target_path: output_dir,
            });

            let app = Router::new()
                .route("/", get(halaman_terima_html))
                .route("/upload", post(handle_upload))
                .route("/text", post(handle_text))
                .layer(DefaultBodyLimit::disable())
                .with_state(state);

            let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
            println!("Menunggu kiriman dari HP... (Ctrl+C untuk berhenti)");
            axum::serve(listener, app).await.unwrap();
        }
    }
}

fn tampilkan_qrcode(url: &str) {
    if let Ok(code) = QrCode::new(url.as_bytes()) {
        let string = code
            .render::<unicode::Dense1x2>()
            .dark_color(unicode::Dense1x2::Light)
            .light_color(unicode::Dense1x2::Dark)
            .quiet_zone(true)
            .build();
        println!("{}", string);
        println!("Scan QR di atas pakai kamera HP (Wi-Fi harus sama).\n");
    }
}

fn salin_ke_clipboard(teks: &str) -> bool {
    for (cmd, args) in [("wl-copy", vec![]), ("xclip", vec!["-selection", "clipboard"])] {
        if let Ok(mut child) = Command::new(cmd)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                if stdin.write_all(teks.as_bytes()).is_ok() {
                    drop(stdin);
                    if let Ok(status) = child.wait() {
                        if status.success() {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

// --- HANDLER: DOWNLOAD (LAPTOP -> HP) ---
async fn halaman_kirim_html(State(state): State<Arc<AppState>>) -> Html<String> {
    let file_name = state
        .target_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();

    let html = format!(
        r#"<!DOCTYPE html>
        <html lang="id">
        <head>
            <meta charset="UTF-8">
            <meta name="viewport" content="width=device-width, initial-scale=1.0">
            <title>AirDrop Lokal - Unduh File</title>
            <style>
                body {{ font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; background: #0f172a; color: #f8fafc; display: flex; align-items: center; justify-content: center; min-height: 100vh; margin: 0; padding: 20px; box-sizing: border-box; }}
                .card {{ background: #1e293b; border: 1px solid #334155; border-radius: 16px; padding: 24px; width: 100%; max-width: 400px; text-align: center; box-shadow: 0 10px 25px -5px rgba(0,0,0,0.3); }}
                h1 {{ font-size: 1.5rem; margin-bottom: 8px; color: #38bdf8; }}
                p {{ color: #94a3b8; font-size: 0.9rem; margin-bottom: 24px; }}
                .file-box {{ background: #0f172a; border: 1px dashed #38bdf8; border-radius: 12px; padding: 20px; margin-bottom: 24px; word-break: break-all; }}
                .file-icon {{ font-size: 3rem; margin-bottom: 8px; }}
                .file-name {{ font-weight: 600; font-size: 1.1rem; color: #f1f5f9; }}
                .btn {{ display: inline-block; width: 100%; background: #0284c7; color: white; padding: 14px; border: none; border-radius: 10px; font-size: 1rem; font-weight: bold; text-decoration: none; box-sizing: border-box; transition: background 0.2s; cursor: pointer; }}
                .btn:hover {{ background: #0369a1; }}
                .footer {{ font-size: 0.75rem; color: #64748b; margin-top: 16px; }}
            </style>
        </head>
        <body>
            <div class="card">
                <div class="file-icon">📦</div>
                <h1>Terima File dari Laptop</h1>
                <p>File siap diunduh di HP lu</p>
                <div class="file-box">
                    <div class="file-name">{}</div>
                </div>
                <a href="/download" class="btn" download="{}">Unduh File Sekarang</a>
                <div class="footer">Kecepatan Wi-Fi Lokal • Tanpa Internet</div>
            </div>
        </body>
        </html>"#,
        file_name, file_name
    );
    Html(html)
}

async fn handle_download(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let path = &state.target_path;
    let file_name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();

    match fs::read(path).await {
        Ok(contents) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            println!("📤 Mengirim '{}' ke HP...", file_name);
            Response::builder()
                .header(header::CONTENT_TYPE, mime.as_ref())
                .header(
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"{}\"", file_name),
                )
                .body(axum::body::Body::from(contents))
                .unwrap()
                .into_response()
        }
        Err(_) => (StatusCode::NOT_FOUND, "File tidak ditemukan di laptop").into_response(),
    }
}

// --- HANDLER: UPLOAD (HP -> LAPTOP) ---
async fn halaman_terima_html() -> Html<String> {
    let html = r#"<!DOCTYPE html>
    <html lang="id">
    <head>
        <meta charset="UTF-8">
        <meta name="viewport" content="width=device-width, initial-scale=1.0">
        <title>AirDrop Lokal - Kirim ke Laptop</title>
        <style>
            body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; background: #0f172a; color: #f8fafc; display: flex; align-items: center; justify-content: center; min-height: 100vh; margin: 0; padding: 16px; box-sizing: border-box; }
            .card { background: #1e293b; border: 1px solid #334155; border-radius: 16px; padding: 24px; width: 100%; max-width: 420px; box-shadow: 0 10px 25px -5px rgba(0,0,0,0.3); }
            h1 { font-size: 1.4rem; color: #38bdf8; margin: 0 0 4px 0; text-align: center; }
            p { color: #94a3b8; font-size: 0.85rem; margin: 0 0 20px 0; text-align: center; }
            .tab-container { display: flex; border-bottom: 2px solid #334155; margin-bottom: 20px; }
            .tab { flex: 1; text-align: center; padding: 10px; cursor: pointer; color: #94a3b8; font-weight: 600; border-bottom: 2px solid transparent; margin-bottom: -2px; }
            .tab.active { color: #38bdf8; border-bottom: 2px solid #38bdf8; }
            .pane { display: none; }
            .pane.active { display: block; }
            .drop-area { border: 2px dashed #0284c7; background: #0f172a; border-radius: 12px; padding: 32px 16px; text-align: center; cursor: pointer; transition: background 0.2s; }
            .drop-area:active { background: #1e293b; }
            .file-input { display: none; }
            .upload-icon { font-size: 2.5rem; margin-bottom: 12px; }
            textarea { width: 100%; height: 120px; background: #0f172a; border: 1px solid #334155; border-radius: 10px; color: #f1f5f9; padding: 12px; font-family: inherit; box-sizing: border-box; resize: none; margin-bottom: 16px; font-size: 0.95rem; }
            textarea:focus { outline: none; border-color: #38bdf8; }
            .btn { width: 100%; background: #0284c7; color: white; padding: 14px; border: none; border-radius: 10px; font-size: 1rem; font-weight: bold; cursor: pointer; transition: background 0.2s; }
            .btn:hover { background: #0369a1; }
            #status { margin-top: 16px; padding: 12px; border-radius: 8px; font-size: 0.85rem; text-align: center; display: none; word-break: break-all; }
            .success { background: #065f46; color: #34d399; }
            .error { background: #7f1d1d; color: #f87171; }
            .progress { background: #1e3a8a; color: #60a5fa; }
        </style>
    </head>
    <body>
        <div class="card">
            <h1>Kirim ke Laptop</h1>
            <p>Kirim file atau teks langsung ke terminal laptop</p>
            
            <div class="tab-container">
                <div class="tab active" onclick="switchTab('file')">📁 File</div>
                <div class="tab" onclick="switchTab('text')">📝 Teks / Link</div>
            </div>

            <div id="file-pane" class="pane active">
                <div class="drop-area" onclick="document.getElementById('file-input').click()">
                    <div class="upload-icon">📤</div>
                    <div style="font-weight: 600; margin-bottom: 4px;">Pilih File dari HP</div>
                    <div style="font-size: 0.8rem; color: #64748b;">Foto, Video, Dokumen, dll.</div>
                </div>
                <input type="file" id="file-input" class="file-input" onchange="uploadFile()">
            </div>

            <div id="text-pane" class="pane">
                <textarea id="text-input" placeholder="Ketik pesan, catatan, atau tempel link di sini..."></textarea>
                <button class="btn" onclick="sendText()">Kirim Teks</button>
            </div>

            <div id="status"></div>
        </div>

        <script>
            function switchTab(type) {
                document.querySelectorAll('.tab').forEach(t => t.classList.remove('active'));
                document.querySelectorAll('.pane').forEach(p => p.classList.remove('active'));
                if (type === 'file') {
                    document.querySelector('.tab:nth-child(1)').classList.add('active');
                    document.getElementById('file-pane').classList.add('active');
                } else {
                    document.querySelector('.tab:nth-child(2)').classList.add('active');
                    document.getElementById('text-pane').classList.add('active');
                }
            }

            function showStatus(msg, type) {
                const s = document.getElementById('status');
                s.style.display = 'block';
                s.className = type;
                s.innerText = msg;
            }

            async function uploadFile() {
                const input = document.getElementById('file-input');
                if (!input.files.length) return;
                
                const file = input.files[0];
                const formData = new FormData();
                formData.append('file', file);

                showStatus(`Mengunggah "${file.name}"...`, 'progress');

                try {
                    const res = await fetch('/upload', { method: 'POST', body: formData });
                    if (res.ok) {
                        showStatus(`Berhasil! "${file.name}" terkirim ke laptop.`, 'success');
                        input.value = '';
                    } else {
                        showStatus('Gagal mengirim file.', 'error');
                    }
                } catch (e) {
                    showStatus('Koneksi terputus.', 'error');
                }
            }

            async function sendText() {
                const text = document.getElementById('text-input').value.trim();
                if (!text) return;

                showStatus('Mengirim teks...', 'progress');

                try {
                    const res = await fetch('/text', {
                        method: 'POST',
                        headers: { 'Content-Type': 'text/plain' },
                        body: text
                    });
                    if (res.ok) {
                        showStatus('Teks berhasil dikirim ke laptop!', 'success');
                        document.getElementById('text-input').value = '';
                    } else {
                        showStatus('Gagal mengirim teks.', 'error');
                    }
                } catch (e) {
                    showStatus('Koneksi terputus.', 'error');
                }
            }
        </script>
    </body>
    </html>"#
        .to_string();
    Html(html)
}

async fn handle_upload(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> impl IntoResponse {
    while let Ok(Some(field)) = multipart.next_field().await {
        let raw_name = field.file_name().unwrap_or("file_terkirim");
        let file_name = Path::new(raw_name)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file_terkirim")
            .to_string();

        if let Ok(data) = field.bytes().await {
            let size_mb = data.len() as f64 / 1_048_576.0;
            let dest = state.target_path.join(&file_name);

            if fs::write(&dest, data).await.is_ok() {
                println!(
                    "📥 Berhasil menerima: '{}' ({:.2} MB)",
                    file_name, size_mb
                );
                return (StatusCode::OK, "Berhasil").into_response();
            }
        }
    }
    (StatusCode::BAD_REQUEST, "Gagal memproses file").into_response()
}

async fn handle_text(body: String) -> impl IntoResponse {
    let disalin = salin_ke_clipboard(&body);
    println!("\n📝 Teks dari HP{}:", if disalin { " (otomatis disalin ke clipboard)" } else { "" });
    println!("------------------------------");
    println!("{}", body);
    println!("------------------------------\n");
    (StatusCode::OK, "Teks diterima").into_response()
}
