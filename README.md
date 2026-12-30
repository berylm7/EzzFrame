# FrameShift

**DLSS Frame Generation + DLSS Swapper** in one clean, native Windows desktop app built with **Rust + Tauri v2**.

[![Download Latest Release](https://img.shields.io/github/v/release/berylm7/FrameShift?label=Download%20Installer&color=76b900&style=for-the-badge)](https://github.com/berylm7/FrameShift/releases/latest)

---

## Download (Windows x64)

Download and run the single-file installer from the Releases page:

**[Download FrameShift_1.0.0_x64-setup.exe](https://github.com/berylm7/FrameShift/releases/latest/download/FrameShift_1.0.0_x64-setup.exe)**

- Installs cleanly with Desktop & Start Menu shortcuts and an uninstaller.
- Automatically handles Microsoft WebView2 Runtime if missing.
- Automatically fetches and updates the latest `dlssg_for_sm86` engine in the background.

> **Note on Windows SmartScreen:** Because FrameShift is an independent free open-source release without a paid EV code-signing certificate, Windows SmartScreen may show *"Windows protected your PC"* on first run. Click **More info → Run anyway**, or verify the SHA-256 hash listed on the Release page.

---

## Features

- **Cover-Art Game Library:** Automatically scans installed games from **Steam, Epic Games, GOG, Xbox, and custom folders** (or drag & drop any game folder) and displays their cover artwork.
- **DLSS Frame Gen (`dlssg_for_sm86`):**
  - Automatic detection of the real rendering executable (including deep Unreal Engine `Binaries\Win64` layouts).
  - PE import & folder conflict analysis to automatically choose the safest proxy DLL (`version.dll`, `winmm.dll`, `dbghelp.dll`, `dinput8.dll`, `dxgi.dll`, `d3d12.dll`).
  - Automatic upgrade of legacy Gen-A `nvngx_dlssg.dll` files with full backup and 1-click restore.
  - Silent background auto-updates from official `dlssg_for_sm86` releases.
- **DLSS Swapper:**
  - Detects `nvngx_dlss.dll`, `nvngx_dlssg.dll`, `nvngx_dlssd.dll`, `libxess.dll`, and `amd_fidelityfx_dx12.dll` inside each game.
  - Downloads only official digitally signed versions from the community DLSS Swapper manifest with **MD5 verification**, automatic backup, and 1-click restore.
- **Built-in Anti-Cheat Protection:**
  - Online / anti-cheat titles (Easy Anti-Cheat, BattlEye, Vanguard, VAC, Ricochet, etc.) are strictly locked in both the UI and Rust backend to protect your gaming accounts.
- **Bilingual UI:** Full **Arabic (RTL)** and **English (LTR)** support with bundled crisp fonts.

---

## Requirements

- **OS:** Windows 10 / Windows 11 (64-bit)
- **For DLSS Frame Gen (`dlssg_for_sm86`):** NVIDIA RTX 20 / 30 / 40 / 50 series GPU, NVIDIA driver **580+**, Hardware-Accelerated GPU Scheduling (**HAGS**) enabled, and DirectX 12 single-player games.
- **For DLSS Swapper:** Any supported game containing swappable DLSS / XeSS / FSR 3.1 DLLs.

---

## Credits

- Frame Generation engine: [sdli1995/dlssg_for_sm86](https://github.com/sdli1995/dlssg_for_sm86)
- Signed upscaler DLL catalog: [beeradmoore/dlss-swapper](https://github.com/beeradmoore/dlss-swapper)

---

## Support

FrameShift is completely free and open source. If it helped you, you can support ongoing development:

- **Ko-fi (PayPal / Card):** https://ko-fi.com/berylm7
- **RedotPay UID:** `1458954306`
- **Binance UID:** `1279468529`
