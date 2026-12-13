# qrdrop

A fast, zero-dependency local **AirDrop-style file & text transfer CLI** between Linux and mobile devices over local Wi-Fi via QR Code, built with Rust.

## Features
- **Zero Mobile App Required:** Scan the terminal QR code with any phone camera to open a lightweight local web UI.
- **Bidirectional Transfer:**
  - **Send (`qrdrop <file>`):** Stream files directly from your laptop to your phone at full local Wi-Fi speed.
  - **Receive (`qrdrop`):** Upload photos, videos, or documents from your phone straight into `~/Downloads` (or a custom directory).
- **Instant Clipboard Sync:** Text and links sent from your phone are automatically copied to your Linux clipboard (`wl-copy` / `xclip`).
- **Single Binary & Offline:** 100% local LAN traffic—no internet connection or third-party cloud servers involved.

## Installation

Make sure you have Rust and Cargo installed:

```bash
git clone [https://github.com/Salmanmaulana28/qrdrop.git](https://github.com/Salmanmaulana28/qrdrop.git)
cd qrdrop
cargo install --path .
```

## Usage

```bash
# Receive files or text from phone (saves to ~/Downloads by default)
qrdrop

# Receive files into a specific folder
qrdrop -o ~/Desktop

# Send a file from laptop to phone
qrdrop path/to/file.pdf

# Use a custom port (default: 8080)
qrdrop -p 9090
```

## Tech Stack
- **Language:** Rust
- **Web Server:** Axum & Tokio (Async I/O)
- **CLI Parsing:** Clap
- **Terminal QR Rendering:** `qrcode` (Unicode dense blocks)
