# EzzFrame (إيز فريم)

**EzzFrame** by [berylm7](https://github.com/berylm7) — **DLSS Frame Generation + AMD FSR 4 / FSR 3.1 (OptiScaler) + DLSS Swapper + Game Mods + Arabic Game Translations + Save Files** in one clean, native Windows desktop app built with **Rust + Tauri v2**.

[![Download Latest Release](https://img.shields.io/github/v/release/berylm7/EzzFrame?label=Download%20Installer&color=76b900&style=for-the-badge)](https://github.com/berylm7/EzzFrame/releases/latest)
[![CI Build & Tests](https://img.shields.io/github/actions/workflow/status/berylm7/EzzFrame/ci.yml?branch=main&label=CI%20Build%20%26%20Tests&style=for-the-badge)](https://github.com/berylm7/EzzFrame/actions/workflows/ci.yml)
[![Discord](https://img.shields.io/badge/Discord-Join%20Community-5865F2?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/nyAgMRwxbq)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue?style=for-the-badge)](LICENSE)
[![Website](https://img.shields.io/badge/Website-EzzFrame-76b900?style=for-the-badge)](https://berylm7.github.io/EzzFrame/)

---

## Download (Windows x64)

Download and run the single-file installer from the Releases page:

**[Download Latest EzzFrame Installer (Windows x64)](https://github.com/berylm7/EzzFrame/releases/latest)**

- Installs cleanly with Desktop & Start Menu shortcuts and an uninstaller.
- Automatically handles Microsoft WebView2 Runtime if missing.
- Automatically checks for newer `EzzFrame` releases and keeps engines updated in the background.

> **Security & Windows SmartScreen:** EzzFrame is 100% open source with **zero telemetry** and **no background services**. Because it is an independent free release without a paid EV code-signing certificate, Windows SmartScreen may show *"Windows protected your PC"* on first run. Every cloud-built release includes a **SHA-256 checksum** and **GitHub Build Provenance Attestation** — see [SECURITY.md](SECURITY.md) or compile from source below.

---

## Features

- **Universal Cover-Art Game Library:** Automatically scans installed games from **Steam, Epic Games, GOG, Xbox, and custom folders** (or drag & drop any game folder) and fetches official HD cover artwork & hero banners automatically.
- **RTX 4000 Multi-Frame Gen (`Universal MFG Unlocker`):**
  - Dedicated 1-click **3X / 4X / 6X + Dynamic MFG** support for **RTX 4000** GPUs via [dashdogy/MFG-Unlocker](https://github.com/dashdogy/MFG-Unlocker) with automatic SHA-256 verification, proxy switching, and in-game `Backspace` menu.
- **RTX 5000 Native Driver MFG (`NVAPI DRS`):**
  - Native hardware **2X / 3X / 4X** Multi-Frame Generation driver override directly via NVIDIA DRS — zero DLL injection.
- **DLSS Frame Gen (`dlssg_for_sm86` for RTX 20 / 30):**
  - Automatic detection of the real rendering executable (including deep Unreal Engine `Binaries\Win64` layouts).
  - PE import & folder conflict analysis to automatically choose the safest proxy DLL (`version.dll`, `winmm.dll`, `dbghelp.dll`, `dinput8.dll`, `dxgi.dll`, `d3d12.dll`).
  - Automatic upgrade of legacy Gen-A `nvngx_dlssg.dll` files with full backup and 1-click restore.
  - One-click Windows HAGS settings shortcut when GPU scheduling is turned off.
- **AMD FSR 4.1.2 / FSR 3.1 / Intel XeSS & Frame Gen (`OptiScaler`):**
  - Smart GPU defaults for **AMD RX 9000 / 7000 / 6000** (official FSR 4 FP8/INT8), **RX 5000 / RX 500**, **NVIDIA GTX 16 / GTX 10 / GTX 9** (automatic `Dxgi` spoofing + crash-free `FSR 3.1 + FSR-FG` defaults), **Intel Arc**, and **NVIDIA RTX**.
  - Automatically downloads and extracts official `OptiScaler` releases (`.7z`), auto-selects conflict-free proxy DLLs, configures `OptiScaler.ini`, and cleanly restores all backups on uninstall.
- **DLSS Swapper + DLSS 4 Model Presets (`Preset K` / `Preset J` / `Latest`):**
  - Detects `nvngx_dlss.dll`, `nvngx_dlssg.dll`, `nvngx_dlssd.dll`, `libxess.dll`, and `amd_fidelityfx_dx12.dll` inside each game.
  - Downloads only official digitally signed versions from the community DLSS Swapper manifest with **MD5 verification**, automatic backup, and 1-click restore.
  - Built-in **NVIDIA Driver DLSS 4 Preset Override** (NVAPI DRS) to force **Preset K / J / Latest** per game with 1 click.
  - Global **Restore All Games** button to revert every modified game back to stock safely.
- **Game Mod Manager (`المودات` — 205+ Supported Games):**
  - Curated support for 205+ titles (including Cyberpunk 2077, RDR2, Elden Ring, GTA V, Resident Evil, Unreal Engine 5 games like *The Blood of Dawnwalker*, and more) with 1-click open-source mod loaders, Nexus Mods links, automatic backups, and safe removal.
- **Dedicated Arabic Translations (`تعريب الألعاب`) & Save Files (`ملفات الحفظ`):**
  - 1-click installation from live catalogs with automatic backups, safe removal, and Windows Defender scanning on external installers.
- **Built-in Anti-Cheat Protection:**
  - Online / anti-cheat titles (Easy Anti-Cheat, BattlEye, Vanguard, VAC, Ricochet, etc.) are strictly locked in both the UI and Rust backend to protect your gaming accounts.
- **Bilingual UI:** Full **Arabic (RTL)** and **English (LTR)** support with bundled crisp fonts.

---

## Trust, Verification & Build from Source

Read our full transparency & network disclosure policy in **[SECURITY.md](SECURITY.md)**.

### Verify a Downloaded Release
```powershell
# 1. Verify GitHub Build Provenance (cloud-built releases)
gh attestation verify EzzFrame_<version>_x64-setup.exe --repo berylm7/EzzFrame

# 2. Verify SHA-256 hash against SHA256SUMS.txt on the Releases page
Get-FileHash .\EzzFrame_<version>_x64-setup.exe -Algorithm SHA256
```

### Build It Yourself from Source (Windows)
Prerequisites: [Node.js 20+](https://nodejs.org/) and [Rust (stable)](https://rustup.rs/).

```powershell
git clone https://github.com/berylm7/EzzFrame.git
cd EzzFrame
npm ci
npm run tauri -- build
```
The compiled installer will be generated at `src-tauri\target\release\bundle\nsis\EzzFrame_*_x64-setup.exe`.

---

## Requirements

- **OS:** Windows 10 / Windows 11 (64-bit)
- **For DLSS Frame Gen (`dlssg_for_sm86`):** NVIDIA RTX 20 / 30 / 40 / 50 series GPU, NVIDIA driver **580+**, Hardware-Accelerated GPU Scheduling (**HAGS**) enabled, and DirectX 12 single-player games.
- **For AMD FSR / OptiScaler:** AMD Radeon **RX 9000 / 7000 / 6000** (official FSR 4 FP8/INT8), **RX 5000 / RX 500 / Ryzen APU / Intel Arc / NVIDIA GTX** (FSR 3.1 / XeSS + FSR-FG), single-player games.
- **For DLSS Swapper:** Any supported game containing swappable DLSS / XeSS / FSR 3.1 DLLs.

---

## Credits

- Frame Generation engine (RTX): [sdli1995/dlssg_for_sm86](https://github.com/sdli1995/dlssg_for_sm86)
- AMD FSR 4 / FSR 3.1 / XeSS / FSR-FG engine: [optiscaler/OptiScaler](https://github.com/optiscaler/OptiScaler) *(free & open source; EzzFrame is an independent community manager, not an official OptiScaler product)*
- Signed upscaler DLL catalog: [beeradmoore/dlss-swapper](https://github.com/beeradmoore/dlss-swapper)

---

## نبذة بالعربية — إيز فريم (EzzFrame)

**EzzFrame (إيز فريم)** من تطوير **berylm7** هو برنامج مجاني ومفتوح المصدر بالكامل لنظام ويندوز (Windows 10/11 64-bit) بدون أي تتبّع أو خدمات خلفية، يجمع في واجهة واحدة عربية وإنجليزية:

- **توليد الإطارات DLSS Frame Generation & Multi-Frame Gen** لكروت NVIDIA RTX 20 / 30 / 40 / 50.
- **AMD FSR 4 / FSR 3.1 / XeSS (OptiScaler) & FSR-FG** لكروت AMD Radeon RX 500 / 5000 / 6000 / 7000 / 9000 و Intel Arc و NVIDIA GTX / RTX.
- **DLSS Swapper + DLSS 4 Model Presets** لتحديث ملفات DLL الرسمية بأمان مع نسخ احتياطي واسترجاع بضغطة زر.
- **إدارة المودات (205+ لعبة)، تعريب الألعاب، وملفات الحفظ** مع حماية كاملة ضد التعديل على ألعاب الأونلاين (Anti-Cheat).
- **الدعم والمجتمع والشكاوى:** [سيرفر الديسكورد الرسمي](https://discord.gg/nyAgMRwxbq) | **سياسة الأمان والشفافية:** [SECURITY.md](SECURITY.md)

رابط التحميل الرسمي: [berylm7/EzzFrame Releases](https://github.com/berylm7/EzzFrame/releases/latest) | الموقع الرسمي: [EzzFrame](https://berylm7.github.io/EzzFrame/)

---

## Code Signing Policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/) *(pending SignPath Foundation approval)*.

- **Committers and reviewers:** [berylm7](https://github.com/berylm7) (Bashar Aldoss)
- **Approvers:** [berylm7](https://github.com/berylm7) (Bashar Aldoss)
- **Privacy:** This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. See [SECURITY.md](SECURITY.md) for the full policy.

---

## Support

EzzFrame is completely free and open source. If it helped you, you can support ongoing development:

- **Discord (Support & Bug Reports):** https://discord.gg/nyAgMRwxbq
- **Ko-fi (PayPal / Card):** https://ko-fi.com/berylm7
- **RedotPay UID:** `1458954306`
- **Binance UID:** `1279468529`
