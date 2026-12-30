# EzzFrame (إيز فريم)

**EzzFrame** by [berylm7](https://github.com/berylm7) (part of [EZZPC](https://ezzpc.store/ezzframe)) — **DLSS Frame Generation + AMD FSR 4 (OptiScaler) + DLSS Swapper + Arabic Game Translations** in one clean, native Windows desktop app built with **Rust + Tauri v2**.

[![Download Latest Release](https://img.shields.io/github/v/release/berylm7/EzzFrame?label=Download%20Installer&color=76b900&style=for-the-badge)](https://github.com/berylm7/EzzFrame/releases/latest)
[![Website](https://img.shields.io/badge/Website-EzzFrame-76b900?style=for-the-badge)](https://berylm7.github.io/EzzFrame/)
[![EZZPC Page](https://img.shields.io/badge/EZZPC-ezzpc.store%2Fezzframe-00E5FF?style=for-the-badge)](https://ezzpc.store/ezzframe)

---

## Download (Windows x64)

Download and run the single-file installer from the Releases page:

**[Download Latest EzzFrame Installer (Windows x64)](https://github.com/berylm7/EzzFrame/releases/latest)**

- Installs cleanly with Desktop & Start Menu shortcuts and an uninstaller.
- Automatically handles Microsoft WebView2 Runtime if missing.
- Automatically checks for newer `EzzFrame` releases and keeps the `dlssg_for_sm86` engine updated in the background.

> **Note on Windows SmartScreen:** Because EzzFrame is an independent free open-source release without a paid EV code-signing certificate, Windows SmartScreen may show *"Windows protected your PC"* on first run. Click **More info → Run anyway**, or verify the SHA-256 hash listed on the Release page.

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
  - Silent background auto-updates from official `dlssg_for_sm86` releases.
- **AMD FSR 4.1.2 & Frame Gen (`OptiScaler`):**
  - Full support for **AMD Radeon RX 9000 (RDNA 4 FP8)**, **RX 7000 (RDNA 3 INT8)**, **RX 6000 (RDNA 2 official INT8)**, **RX 5000 (RDNA 1 INT8 Lite)**, **Ryzen APUs**, **Intel Arc**, and **NVIDIA GTX/RTX**.
  - Automatically downloads and extracts official signed `OptiScaler` releases (`.7z`), auto-selects conflict-free proxy DLLs, configures `OptiScaler.ini` (`Fsr4Update`, `Fsr4ForceEnableInt8`, `FSR-FG` / `Nukem FSR3`, `Fakenvapi` DXGI spoofing), and cleanly restores all backups on uninstall.
- **DLSS Swapper + DLSS 4 Model Presets (`Preset K` / `Preset J` / `Latest`):**
  - Detects `nvngx_dlss.dll`, `nvngx_dlssg.dll`, `nvngx_dlssd.dll`, `libxess.dll`, and `amd_fidelityfx_dx12.dll` inside each game.
  - Downloads only official digitally signed versions from the community DLSS Swapper manifest with **MD5 verification**, automatic backup, and 1-click restore.
  - Built-in **NVIDIA Driver DLSS 4 Preset Override** (NVAPI DRS) to force **Preset K / J / Latest** per game with 1 click — no NVIDIA Profile Inspector needed.
  - Global **Restore All Games** button to revert every modified game back to stock safely.
- **Dedicated Arabic Translations Page (`تعريب الألعاب`):**
  - Separate section powered by the live [berylm7/FrameShift-Arabic](https://github.com/berylm7/FrameShift-Arabic) catalog — newly added translations appear automatically with 1-click install, automatic Unreal Engine `Content\Paks\~mods` detection, full backup/removal, and local `.zip`/`.7z`/`.pak` support.
- **Built-in Anti-Cheat Protection:**
  - Online / anti-cheat titles (Easy Anti-Cheat, BattlEye, Vanguard, VAC, Ricochet, etc.) are strictly locked in both the UI and Rust backend to protect your gaming accounts.
- **Bilingual UI:** Full **Arabic (RTL)** and **English (LTR)** support with bundled crisp fonts.

---

## Requirements

- **OS:** Windows 10 / Windows 11 (64-bit)
- **For DLSS Frame Gen (`dlssg_for_sm86`):** NVIDIA RTX 20 / 30 / 40 / 50 series GPU, NVIDIA driver **580+**, Hardware-Accelerated GPU Scheduling (**HAGS**) enabled, and DirectX 12 single-player games.
- **For AMD FSR 4 / OptiScaler:** AMD Radeon **RX 9000 / 7000 / 6000** (official FP8/INT8), **RX 5000 / Ryzen APU / Intel Arc / NVIDIA GTX** (FSR 4 Lite INT8 or FSR 3.1 + FSR-FG), single-player games.
- **For DLSS Swapper:** Any supported game containing swappable DLSS / XeSS / FSR 3.1 DLLs.

---

## Credits

- Frame Generation engine (RTX): [sdli1995/dlssg_for_sm86](https://github.com/sdli1995/dlssg_for_sm86)
- AMD FSR 4 / XeSS / FSR-FG engine: [optiscaler/OptiScaler](https://github.com/optiscaler/OptiScaler) *(free & open source; EzzFrame is an independent community manager, not an official OptiScaler product)*
- Signed upscaler DLL catalog: [beeradmoore/dlss-swapper](https://github.com/beeradmoore/dlss-swapper)

---

## نبذة بالعربية — إيز فريم (EzzFrame)

**EzzFrame (إيز فريم)** من تطوير **berylm7** (ضمن منظومة [EZZPC](https://ezzpc.store/ezzframe)) هو برنامج مجاني ومفتوح المصدر لنظام ويندوز (Windows 10/11 64-bit) يجمع في واجهة واحدة عربية وإنجليزية:

- **توليد الإطارات DLSS Frame Generation & Multi-Frame Gen** لكروت NVIDIA RTX 20 / 30 / 40 / 50.
- **AMD FSR 4 (OptiScaler) & FSR-FG** لكروت AMD Radeon RX 5000 / 6000 / 7000 / 9000 و Intel Arc و NVIDIA.
- **DLSS Swapper + DLSS 4 Model Presets** لتحديث ملفات DLL الرسمية بأمان مع نسخ احتياطي واسترجاع بضغطة زر.
- **قسم تعريب الألعاب (Arabic Game Translations)** لتثبيت التعريبات الجاهزة تلقائياً مع دعم حماية ألعاب الأونلاين (Anti-Cheat Protection).

رابط التحميل الرسمي: [berylm7/EzzFrame Releases](https://github.com/berylm7/EzzFrame/releases/latest) | الموقع الرسمي: [EzzFrame](https://berylm7.github.io/EzzFrame/) | صفحة EZZPC: [ezzpc.store/ezzframe](https://ezzpc.store/ezzframe)

---

## Support

EzzFrame is completely free and open source. If it helped you, you can support ongoing development:

- **Ko-fi (PayPal / Card):** https://ko-fi.com/berylm7
- **RedotPay UID:** `1458954306`
- **Binance UID:** `1279468529`
