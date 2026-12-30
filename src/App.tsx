import { useCallback, useEffect, useMemo, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { ArrowLeft, Play } from "lucide-react";
import { api } from "./api";
import { AdvancedPanel } from "./components/AdvancedPanel";
import { ArabicPatchesView } from "./components/ArabicPatchesView";
import { DlssSwapperTab } from "./components/DlssSwapperTab";
import { GameLibraryView } from "./components/GameLibraryView";
import { LogDrawer } from "./components/LogDrawer";
import { OptiScalerTab } from "./components/OptiScalerTab";
import { SupportModal } from "./components/SupportModal";
import { TopBar } from "./components/TopBar";
import { dict, type Lang } from "./i18n";
import type {
  AppUpdateInfo,
  ArabicCatalog,
  ArabicPatchEntry,
  ArabicPatchManifest,
  BootstrapState,
  DlssManifestSummary,
  DlssMfgDriverOverride,
  DlssMfgDriverStatus,
  DlssPresetOverride,
  DlssPresetStatus,
  GameAnalysis,
  GameArtwork,
  GameEntry,
  GameSwappableDll,
  IniConfig,
  LogDiagnostics,
  ManifestDllRecord,
  MfgUnlockerGameStatus,
  OptiScalerConfig,
  OptiScalerGameStatus,
  PackageCapabilities,
  PresetKind,
  SwappableDllKind,
} from "./types";

const DEFAULT_CONFIG: IniConfig = {
  enabled: true,
  engine: "DLSS",
  maxGeneratedFrames: 3,
  dlssgOptimized: 1,
  dlssgMode: "Quality",
  dlssgPreset: "A",
  xefgMode: "Quality",
  xefgFlowResolution: "Middle",
  xefgUseHudless: "Auto",
  srMode: "Off",
  rrMode: "Off",
  runtimeMode: "Bundled",
  loggingLevel: 1,
  loggingDirectory: "dlssg_sm86\\logs",
  debugHud: false,
  toggleOfficialKey: null,
  markerScale: 3,
  frameTiming: false,
  spoofArchToGame: "Auto",
  spoofArchValue: "Auto",
  extraKeys: {},
};

const EMPTY_CAPS: PackageCapabilities = {
  hasXefg: true,
  hasSr: false,
  hasRr: false,
};

const DEFAULT_OPTI_CONFIG: OptiScalerConfig = {
  upscaler: "fsr4",
  fsr4Int8Mode: "auto",
  frameGen: "fsrfg",
  spoofDxgi: true,
  watermark: false,
  proxyName: "dxgi.dll",
};

export default function App() {
  const [boot, setBoot] = useState<BootstrapState | null>(null);
  const [lang, setLang] = useState<Lang>("ar");
  const [games, setGames] = useState<GameEntry[]>([]);
  const [artworks, setArtworks] = useState<Record<string, GameArtwork>>({});
  const [analyses, setAnalyses] = useState<Record<string, GameAnalysis>>({});

  // Top-level section: "library" (Frame Gen / FSR 4 / Swapper) vs "arabic" (Arabic Patches catalog)
  const [activeSection, setActiveSection] = useState<"library" | "arabic">(
    "library"
  );
  const [arabicCatalog, setArabicCatalog] = useState<ArabicCatalog | null>(
    null
  );
  const [loadingArabic, setLoadingArabic] = useState(false);
  const [installedArabic, setInstalledArabic] = useState<ArabicPatchManifest[]>(
    []
  );
  const [busyArabicKey, setBusyArabicKey] = useState<string | null>(null);

  // View router: null = Full Library Grid; string = Game Detail View
  const [activeGameId, setActiveGameId] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<
    "frameGen" | "optiscaler" | "swapper"
  >("frameGen");
  const [optiStatuses, setOptiStatuses] = useState<
    Record<string, OptiScalerGameStatus>
  >({});
  const [optiConfig, setOptiConfig] =
    useState<OptiScalerConfig>(DEFAULT_OPTI_CONFIG);
  const [mfgStatuses, setMfgStatuses] = useState<
    Record<string, MfgUnlockerGameStatus>
  >({});
  const [mfgProxy, setMfgProxy] = useState<string>("version.dll");

  const [selectedProxy, setSelectedProxy] = useState<string>("");
  const [allowBackupForeign, setAllowBackupForeign] = useState(false);
  const [upgradeGenARuntime, setUpgradeGenARuntime] = useState(true);
  const [config, setConfig] = useState<IniConfig>(DEFAULT_CONFIG);
  const [activePreset, setActivePreset] = useState<PresetKind | "custom">(
    "recommended"
  );

  // DLSS Swapper state
  const [manifest, setManifest] = useState<DlssManifestSummary | null>(null);
  const [loadingManifest, setLoadingManifest] = useState(false);
  const [gameDlls, setGameDlls] = useState<Record<string, GameSwappableDll[]>>(
    {}
  );
  const [swappingKind, setSwappingKind] = useState<SwappableDllKind | null>(
    null
  );
  const [dlssPresets, setDlssPresets] = useState<
    Record<string, DlssPresetStatus>
  >({});
  const [savingPreset, setSavingPreset] = useState(false);
  const [dlssMfgOverrides, setDlssMfgOverrides] = useState<
    Record<string, DlssMfgDriverStatus>
  >({});
  const [savingMfgOverride, setSavingMfgOverride] = useState(false);

  // App self-updater & global restore state
  const [appUpdate, setAppUpdate] = useState<AppUpdateInfo | null>(null);
  const [updatingApp, setUpdatingApp] = useState(false);
  const [restoringAll, setRestoringAll] = useState(false);

  const [scanning, setScanning] = useState(false);
  const [syncingEngine, setSyncingEngine] = useState(false);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [dragging, setDragging] = useState(false);
  const [showSupport, setShowSupport] = useState(false);
  const [logDiag, setLogDiag] = useState<LogDiagnostics | null>(null);
  const [toast, setToast] = useState<{
    kind: "ok" | "err";
    text: string;
  } | null>(null);

  const t = dict[lang];

  const pushToast = useCallback((kind: "ok" | "err", text: string) => {
    setToast({ kind, text });
    window.setTimeout(() => {
      setToast((prev) => (prev?.text === text ? null : prev));
    }, 4500);
  }, []);

  useEffect(() => {
    document.documentElement.lang = lang;
    document.documentElement.dir = lang === "ar" ? "rtl" : "ltr";
  }, [lang]);

  const activePackage = useMemo(() => {
    if (!boot) return null;
    return (
      boot.packages.find((p) => p.id === boot.activePackageId) ??
      boot.packages[0] ??
      null
    );
  }, [boot]);

  const selectedGame = useMemo(
    () => games.find((g) => g.id === activeGameId) ?? null,
    [games, activeGameId]
  );

  const selectedAnalysis = activeGameId ? analyses[activeGameId] ?? null : null;

  const loadArtworksForGames = useCallback(async (list: GameEntry[]) => {
    for (const g of list) {
      api
        .getGameArtwork(g.id)
        .then((art) => {
          if (art.coverDataUri || art.heroDataUri) {
            setArtworks((prev) => ({ ...prev, [g.id]: art }));
          }
        })
        .catch(() => {});
    }
  }, []);

  const refreshAnalysis = useCallback(
    async (gameId: string, syncControls = true) => {
      try {
        const res = await api.analyzeGame(gameId);
        setAnalyses((prev) => ({ ...prev, [gameId]: res }));
        if (syncControls) {
          setSelectedProxy(
            res.installedProxy || res.recommendation.proxyName || "version.dll"
          );
          setAllowBackupForeign(false);
          setUpgradeGenARuntime(res.dlssgGeneration === "genA");
          if (res.currentIni) {
            setConfig(res.currentIni);
            setActivePreset("custom");
          } else {
            setConfig(DEFAULT_CONFIG);
            setActivePreset("recommended");
          }
        }
      } catch (e) {
        pushToast("err", String(e));
      }
    },
    [pushToast]
  );

  const loadBootstrap = useCallback(async () => {
    try {
      const data = await api.getBootstrapState();
      setBoot(data);
      setLang(data.language === "en" ? "en" : "ar");
      setGames(data.games);
      void loadArtworksForGames(data.games);
      // Lightweight background analysis for safe games to show "Enabled" pills on library cards
      for (const g of data.games) {
        if (!g.anticheat?.detected) {
          api
            .analyzeGame(g.id)
            .then((res) => setAnalyses((prev) => ({ ...prev, [g.id]: res })))
            .catch(() => {});
          api
            .getOptiScalerStatus(g.id)
            .then((st) => setOptiStatuses((prev) => ({ ...prev, [g.id]: st })))
            .catch(() => {});
          api
            .getMfgUnlockerStatus(g.id)
            .then((st) => setMfgStatuses((prev) => ({ ...prev, [g.id]: st })))
            .catch(() => {});
        }
      }
    } catch (e) {
      pushToast("err", String(e));
    }
  }, [loadArtworksForGames, pushToast]);

  useEffect(() => {
    void loadBootstrap();
  }, [loadBootstrap]);

  // Silent background auto-update for the Frame Gen engine (GitHub releases)
  useEffect(() => {
    let cancelled = false;
    setSyncingEngine(true);
    api
      .autoSyncEnginePackage(false)
      .then((res) => {
        if (cancelled) return;
        if (res.status === "updated") {
          void loadBootstrap();
          if (res.version) {
            pushToast("ok", `${t.toastEngineAutoUpdated} v${res.version}`);
          }
        }
      })
      .catch(() => {})
      .finally(() => {
        if (!cancelled) setSyncingEngine(false);
      });
    return () => {
      cancelled = true;
    };
    // Run once on startup
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Silent startup check for newer FrameShift releases on GitHub
  useEffect(() => {
    let cancelled = false;
    api
      .checkAppUpdate()
      .then((info) => {
        if (!cancelled && info.available) {
          setAppUpdate(info);
        }
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, []);

  const loadManifest = useCallback(
    async (forceRefresh = false) => {
      setLoadingManifest(true);
      try {
        const data = await api.getDlssManifest(forceRefresh);
        setManifest(data);
      } catch (e) {
        pushToast("err", String(e));
      } finally {
        setLoadingManifest(false);
      }
    },
    [pushToast]
  );

  const handleOpenGame = useCallback(
    async (gameId: string) => {
      setActiveGameId(gameId);
      const isRtxGpu = boot?.system?.gpuFamily === "nvidiaRtx";
      setActiveTab(isRtxGpu ? "frameGen" : "optiscaler");
      await refreshAnalysis(gameId, true);
      api
        .getOptiScalerStatus(gameId)
        .then((st) => {
          setOptiStatuses((prev) => ({ ...prev, [gameId]: st }));
          setOptiConfig(st.config);
        })
        .catch(() => {});
      api
        .getMfgUnlockerStatus(gameId)
        .then((st) => {
          setMfgStatuses((prev) => ({ ...prev, [gameId]: st }));
          setMfgProxy(st.activeProxy || st.recommendedProxy || "version.dll");
        })
        .catch(() => {});
      api
        .scanGameDlssDlls(gameId)
        .then((dlls) => setGameDlls((prev) => ({ ...prev, [gameId]: dlls })))
        .catch(() => {});
      api
        .getGameDlssPreset(gameId)
        .then((st) => setDlssPresets((prev) => ({ ...prev, [gameId]: st })))
        .catch(() => {});
      api
        .getGameDlssMfgOverride(gameId)
        .then((st) =>
          setDlssMfgOverrides((prev) => ({ ...prev, [gameId]: st }))
        )
        .catch(() => {});
    },
    [boot?.system?.gpuFamily, refreshAnalysis]
  );

  useEffect(() => {
    if (activeTab === "swapper" && !manifest && !loadingManifest) {
      void loadManifest(false);
    }
  }, [activeTab, manifest, loadingManifest, loadManifest]);

  const loadArabicCatalog = useCallback(
    async (forceRefresh = false) => {
      setLoadingArabic(true);
      try {
        const [cat, installed] = await Promise.all([
          api.getArabicCatalog(forceRefresh),
          api.getInstalledArabicPatches(),
        ]);
        setArabicCatalog(cat);
        setInstalledArabic(installed);
      } catch (e) {
        pushToast("err", String(e));
      } finally {
        setLoadingArabic(false);
      }
    },
    [pushToast]
  );

  useEffect(() => {
    if (activeSection === "arabic" && !arabicCatalog && !loadingArabic) {
      void loadArabicCatalog(false);
    }
  }, [activeSection, arabicCatalog, loadingArabic, loadArabicCatalog]);

  const handleImportSpecificZip = useCallback(
    async (zipPath: string) => {
      setBusyAction("import");
      try {
        await api.importPackage(zipPath);
        await loadBootstrap();
        pushToast("ok", t.toastPackageImported);
      } catch (e) {
        pushToast("err", String(e));
      } finally {
        setBusyAction(null);
      }
    },
    [loadBootstrap, pushToast, t.toastPackageImported]
  );

  const handleAddManualPath = useCallback(
    async (inputPath: string) => {
      setBusyAction("addGame");
      try {
        const entry = await api.addManualGame(inputPath);
        setGames((prev) => {
          const exists = prev.some((g) => g.id === entry.id);
          return exists
            ? prev.map((g) => (g.id === entry.id ? entry : g))
            : [entry, ...prev];
        });
        await handleOpenGame(entry.id);
        if (entry.anticheat?.detected) {
          pushToast("err", t.toastGameAddedBlocked);
        } else {
          pushToast("ok", t.toastGameAdded);
        }
      } catch (e) {
        pushToast("err", String(e));
      } finally {
        setBusyAction(null);
      }
    },
    [handleOpenGame, pushToast, t.toastGameAdded, t.toastGameAddedBlocked]
  );

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "over") {
          setDragging(true);
        } else if (event.payload.type === "leave") {
          setDragging(false);
        } else if (event.payload.type === "drop") {
          setDragging(false);
          const first = event.payload.paths?.[0];
          if (!first) return;
          if (first.toLowerCase().endsWith(".zip")) {
            void handleImportSpecificZip(first);
          } else {
            void handleAddManualPath(first);
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      if (unlisten) unlisten();
    };
  }, [handleImportSpecificZip, handleAddManualPath]);

  const handleToggleLang = async () => {
    const next: Lang = lang === "ar" ? "en" : "ar";
    setLang(next);
    try {
      await api.setLanguage(next);
    } catch {}
  };

  const handleScanGames = async () => {
    setScanning(true);
    try {
      const scanned = await api.scanGames();
      setGames(scanned);
      void loadArtworksForGames(scanned);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setScanning(false);
    }
  };

  const handlePickFolder = async () => {
    const path = await api.pickFolder(t.addFolder);
    if (path) await handleAddManualPath(path);
  };

  const handleAddCustomScanDir = async () => {
    if (!boot) return;
    const dir = await api.pickFolder(t.addScanFolder);
    if (!dir) return;
    const next = Array.from(new Set([...boot.customScanDirs, dir]));
    setScanning(true);
    try {
      const updated = await api.setCustomScanDirs(next);
      setBoot({ ...boot, customScanDirs: next });
      setGames(updated);
      void loadArtworksForGames(updated);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setScanning(false);
    }
  };

  const handleRemoveCustomScanDir = async (dir: string) => {
    if (!boot) return;
    const next = boot.customScanDirs.filter((d) => d !== dir);
    setScanning(true);
    try {
      const updated = await api.setCustomScanDirs(next);
      setBoot({ ...boot, customScanDirs: next });
      setGames(updated);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setScanning(false);
    }
  };

  const handleApplyPreset = async (preset: PresetKind) => {
    try {
      const next = await api.getPresetConfig(preset);
      setConfig(next);
      setActivePreset(preset);
    } catch (e) {
      pushToast("err", String(e));
    }
  };

  const handlePrimaryAction = async () => {
    if (!selectedGame || !selectedAnalysis) return;
    if (selectedAnalysis.anticheat.detected) return;
    if (!activePackage) {
      setBusyAction("install");
      setSyncingEngine(true);
      try {
        const res = await api.autoSyncEnginePackage(true);
        if (res.status === "updated" || res.package) {
          await loadBootstrap();
        } else {
          pushToast("err", t.toastEngineOfflineNeeded);
          return;
        }
      } catch (e) {
        pushToast("err", String(e));
        return;
      } finally {
        setSyncingEngine(false);
        setBusyAction(null);
      }
    }

    if (!selectedAnalysis.installed) {
      setBusyAction("install");
      try {
        const updated = await api.installGameMod({
          gameId: selectedGame.id,
          proxyName: selectedProxy,
          config,
          confirmAnticheat: false,
          allowBackupForeign,
          upgradeGenARuntime:
            selectedAnalysis.dlssgGeneration === "genA" && upgradeGenARuntime,
        });
        setAnalyses((prev) => ({ ...prev, [selectedGame.id]: updated }));
        api
          .getMfgUnlockerStatus(selectedGame.id)
          .then((st) =>
            setMfgStatuses((prev) => ({ ...prev, [selectedGame.id]: st }))
          )
          .catch(() => {});
        pushToast("ok", t.toastInstalled);
      } catch (e) {
        pushToast("err", String(e));
      } finally {
        setBusyAction(null);
      }
      return;
    }

    setBusyAction("save");
    try {
      let latest = selectedAnalysis;
      if (
        selectedAnalysis.installedProxy &&
        selectedProxy &&
        selectedProxy !== selectedAnalysis.installedProxy
      ) {
        latest = await api.switchGameProxy(
          selectedGame.id,
          selectedProxy,
          allowBackupForeign
        );
      }
      latest = await api.applyGameIni(selectedGame.id, config);
      setAnalyses((prev) => ({ ...prev, [selectedGame.id]: latest }));
      pushToast("ok", t.toastConfigSaved);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleSwitchNextProxy = async () => {
    if (!selectedGame || !selectedAnalysis) return;
    const usable = selectedAnalysis.recommendation.candidates.filter(
      (c) =>
        c.availableInPackage &&
        !c.excludedForVulkan &&
        c.role.kind !== "foreignConflict"
    );
    if (usable.length === 0) return;
    const curIdx = usable.findIndex(
      (c) => c.name === (selectedAnalysis.installedProxy || selectedProxy)
    );
    const next = usable[(curIdx + 1) % usable.length];
    if (!next) return;

    setBusyAction("switch");
    try {
      const updated = await api.switchGameProxy(
        selectedGame.id,
        next.name,
        false
      );
      setAnalyses((prev) => ({ ...prev, [selectedGame.id]: updated }));
      setSelectedProxy(next.name);
      pushToast("ok", `${t.toastProxySwitched}: ${next.name}`);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleUpgrade = async () => {
    if (!selectedGame) return;
    setBusyAction("upgrade");
    try {
      const updated = await api.upgradeGameMod(selectedGame.id);
      setAnalyses((prev) => ({ ...prev, [selectedGame.id]: updated }));
      pushToast("ok", t.toastUpgraded);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleUninstall = async () => {
    if (!selectedGame) return;
    setBusyAction("uninstall");
    try {
      const updated = await api.uninstallGameMod(selectedGame.id);
      setAnalyses((prev) => ({ ...prev, [selectedGame.id]: updated }));
      setSelectedProxy(updated.recommendation.proxyName || "version.dll");
      pushToast("ok", t.toastUninstalled);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleInspectLog = async () => {
    if (!selectedGame) return;
    try {
      const diag = await api.inspectGameLog(selectedGame.id);
      setLogDiag(diag);
    } catch (e) {
      pushToast("err", String(e));
    }
  };

  const handleEnableLevel2 = async () => {
    if (!selectedGame) return;
    const next = { ...config, loggingLevel: 2 };
    setConfig(next);
    try {
      const updated = await api.applyGameIni(selectedGame.id, next);
      setAnalyses((prev) => ({ ...prev, [selectedGame.id]: updated }));
      pushToast("ok", t.toastConfigSaved);
    } catch (e) {
      pushToast("err", String(e));
    }
  };

  const handleChangeExe = async (exePath: string) => {
    if (!selectedGame) return;
    try {
      const updated = await api.setGameExe(selectedGame.id, exePath);
      setGames((prev) => prev.map((g) => (g.id === updated.id ? updated : g)));
      await refreshAnalysis(updated.id, true);
    } catch (e) {
      pushToast("err", String(e));
    }
  };

  const handleRemoveManualGame = async () => {
    if (!selectedGame) return;
    try {
      await api.removeGame(selectedGame.id);
      setGames((prev) => prev.filter((g) => g.id !== selectedGame.id));
      setActiveGameId(null);
    } catch (e) {
      pushToast("err", String(e));
    }
  };

  const handleSwapDll = async (
    targetPath: string,
    record: ManifestDllRecord
  ) => {
    if (!selectedGame) return;
    setSwappingKind(record.kind);
    try {
      const updated = await api.swapGameDlss({
        gameId: selectedGame.id,
        targetPath,
        record,
      });
      setGameDlls((prev) => ({ ...prev, [selectedGame.id]: updated }));
      await refreshAnalysis(selectedGame.id, false);
      pushToast("ok", t.toastDllSwapped);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setSwappingKind(null);
    }
  };

  const handleRestoreDll = async (
    kind: SwappableDllKind,
    targetPath: string
  ) => {
    if (!selectedGame) return;
    setSwappingKind(kind);
    try {
      const updated = await api.restoreGameDlss({
        gameId: selectedGame.id,
        kind,
        targetPath,
      });
      setGameDlls((prev) => ({ ...prev, [selectedGame.id]: updated }));
      await refreshAnalysis(selectedGame.id, false);
      pushToast("ok", t.toastDllRestored);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setSwappingKind(null);
    }
  };

  const handleChangeDlssPreset = async (preset: DlssPresetOverride) => {
    if (!selectedGame) return;
    setSavingPreset(true);
    try {
      const status = await api.setGameDlssPreset(selectedGame.id, preset);
      setDlssPresets((prev) => ({ ...prev, [selectedGame.id]: status }));
      pushToast("ok", t.toastDlssPresetSaved);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setSavingPreset(false);
    }
  };

  const handleChangeDlssMfgDriver = async (mode: DlssMfgDriverOverride) => {
    if (!selectedGame) return;
    setSavingMfgOverride(true);
    try {
      const status = await api.setGameDlssMfgOverride(selectedGame.id, mode);
      setDlssMfgOverrides((prev) => ({ ...prev, [selectedGame.id]: status }));
      pushToast("ok", t.toastMfgDriverSaved);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setSavingMfgOverride(false);
    }
  };

  const handleInstallMfgUnlocker = async () => {
    if (!selectedGame) return;
    setBusyAction("mfgInstall");
    try {
      const updated = await api.installMfgUnlocker(selectedGame.id, mfgProxy);
      setMfgStatuses((prev) => ({ ...prev, [selectedGame.id]: updated }));
      setMfgProxy(
        updated.activeProxy || updated.recommendedProxy || "version.dll"
      );
      await refreshAnalysis(selectedGame.id, false);
      api
        .getOptiScalerStatus(selectedGame.id)
        .then((st) =>
          setOptiStatuses((prev) => ({ ...prev, [selectedGame.id]: st }))
        )
        .catch(() => {});
      pushToast("ok", t.toastMfgUnlockerInstalled);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleUninstallMfgUnlocker = async () => {
    if (!selectedGame) return;
    setBusyAction("mfgUninstall");
    try {
      const updated = await api.uninstallMfgUnlocker(selectedGame.id);
      setMfgStatuses((prev) => ({ ...prev, [selectedGame.id]: updated }));
      await refreshAnalysis(selectedGame.id, false);
      pushToast("ok", t.toastMfgUnlockerUninstalled);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleInstallAppUpdate = async () => {
    if (!appUpdate?.downloadUrl) return;
    setUpdatingApp(true);
    try {
      await api.installAppUpdate(appUpdate.downloadUrl);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setUpdatingApp(false);
    }
  };

  const handleRestoreAllGames = async () => {
    setRestoringAll(true);
    try {
      await api.restoreAllGames();
      await loadBootstrap();
      pushToast("ok", t.toastRestoredAll);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setRestoringAll(false);
    }
  };

  const handleInstallOptiScaler = async () => {
    if (!selectedGame) return;
    setBusyAction("optiInstall");
    try {
      const updated = await api.installOptiScaler(selectedGame.id, optiConfig);
      setOptiStatuses((prev) => ({ ...prev, [selectedGame.id]: updated }));
      setOptiConfig(updated.config);
      await refreshAnalysis(selectedGame.id, false);
      pushToast("ok", t.toastOptiInstalled);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleUninstallOptiScaler = async () => {
    if (!selectedGame) return;
    setBusyAction("optiUninstall");
    try {
      const updated = await api.uninstallOptiScaler(selectedGame.id);
      setOptiStatuses((prev) => ({ ...prev, [selectedGame.id]: updated }));
      setOptiConfig(updated.config);
      await refreshAnalysis(selectedGame.id, false);
      pushToast("ok", t.toastOptiUninstalled);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setBusyAction(null);
    }
  };

  const handleInstallArabicEntry = async (
    entry: ArabicPatchEntry,
    detectedGameRoot: string | null
  ) => {
    let targetRoot = detectedGameRoot;
    if (!targetRoot) {
      targetRoot = await api.pickFolder(t.arabicLocalSelectGame);
      if (!targetRoot) return;
    }
    setBusyArabicKey(entry.id);
    try {
      await api.installArabicPatch(entry, targetRoot);
      const installed = await api.getInstalledArabicPatches();
      setInstalledArabic(installed);
      pushToast("ok", t.toastArabicInstalled);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setBusyArabicKey(null);
    }
  };

  const handleRunArabicInstaller = async (
    entry: ArabicPatchEntry,
    detectedGameRoot: string | null
  ) => {
    setBusyArabicKey(entry.id);
    try {
      const res = await api.runArabicInstaller(entry, detectedGameRoot);
      const installed = await api.getInstalledArabicPatches();
      setInstalledArabic(installed);
      pushToast(
        "ok",
        res.manifest ? t.toastArabicInstalled : t.toastArabicInstallerLaunched
      );
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setBusyArabicKey(null);
    }
  };

  const handleUninstallArabic = async (patchKey: string) => {
    setBusyArabicKey(patchKey);
    try {
      await api.uninstallArabicPatch(patchKey);
      const installed = await api.getInstalledArabicPatches();
      setInstalledArabic(installed);
      pushToast("ok", t.toastArabicRemoved);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setBusyArabicKey(null);
    }
  };

  const handleInstallLocalArabic = async () => {
    const gameRoot = await api.pickFolder(t.arabicLocalSelectGame);
    if (!gameRoot) return;
    const patchPath = await api.pickArabicPatchFile(t.arabicLocalPickPatch);
    if (!patchPath) return;
    const gameName = gameRoot.split(/[\\/]/).filter(Boolean).pop() ?? "Game";
    const gameId = gameName.toLowerCase().replace(/[^a-z0-9]+/g, "-");
    setBusyArabicKey(`local-${gameId}`);
    try {
      await api.installLocalArabicPatch({
        patchPath,
        gameRoot,
        gameName,
        gameId,
      });
      const installed = await api.getInstalledArabicPatches();
      setInstalledArabic(installed);
      pushToast("ok", t.toastArabicInstalled);
    } catch (e) {
      pushToast("err", String(e));
    } finally {
      setBusyArabicKey(null);
    }
  };

  if (!boot) {
    return (
      <div className="h-full flex items-center justify-center bg-[#141415] text-[15px] text-[#a1a1a6]">
        ...
      </div>
    );
  }

  const caps = activePackage?.capabilities ?? EMPTY_CAPS;
  const isXess = config.engine.toUpperCase() === "XESS";
  const isBlocked = Boolean(
    selectedAnalysis?.anticheat?.detected || selectedGame?.anticheat?.detected
  );
  const blockedNames =
    selectedAnalysis?.anticheat?.names?.length
      ? selectedAnalysis.anticheat.names
      : selectedGame?.anticheat?.names ?? [];
  const selectedArtwork = activeGameId ? artworks[activeGameId] : undefined;

  return (
    <div className="h-full flex flex-col bg-[#141415] text-[#ededed] relative">
      <TopBar
        t={t}
        lang={lang}
        system={boot.system}
        activeSection={activeSection}
        onSelectSection={(sec) => {
          setActiveSection(sec);
          if (sec === "library") setActiveGameId(null);
        }}
        onOpenSupport={() => setShowSupport(true)}
        onToggleLang={handleToggleLang}
      />

      {/* App self-update bar (shown ONLY when a newer GitHub release exists) */}
      {appUpdate?.available && appUpdate.latestVersion && (
        <div className="px-6 py-2 bg-[#1a1a1c] border-b border-white/[0.08] flex items-center justify-between gap-4 flex-wrap">
          <span className="text-[13px] text-[#ededed]">
            {t.appUpdateAvailable} (
            <bdi dir="ltr" className="font-mono-data text-[#76b900]">
              v{appUpdate.latestVersion}
            </bdi>
            )
          </span>
          <button
            type="button"
            disabled={updatingApp}
            onClick={() => void handleInstallAppUpdate()}
            className="h-7 px-3 rounded-lg bg-[#76b900] hover:bg-[#85cf00] disabled:opacity-50 text-[#0c1106] text-[12px] font-semibold cursor-pointer shrink-0"
          >
            {updatingApp ? t.appUpdating : t.appUpdateNow}
          </button>
        </div>
      )}

      {/* One-click Windows HAGS fix bar (shown ONLY when HAGS is off) */}
      {boot.system.hags === "disabled" && (
        <div className="px-6 py-2 bg-[#e0a346]/10 border-b border-[#e0a346]/25 flex items-center justify-between gap-4 flex-wrap">
          <span className="text-[13px] text-[#f3ca82]">{t.hagsFixBanner}</span>
          <button
            type="button"
            onClick={() => {
              api.openHagsSettings().catch((e) => pushToast("err", String(e)));
            }}
            className="h-7 px-3 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-[#e0a346]/40 text-[#f3ca82] text-[12px] font-medium cursor-pointer shrink-0"
          >
            {t.hagsFixButton}
          </button>
        </div>
      )}

      {/* Shown ONLY on first-ever launch while silently fetching engine in background */}
      {!activePackage && syncingEngine && (
        <div className="px-6 py-2 bg-[#1a1a1c] border-b border-white/[0.08] text-[13px] text-[#a1a1a6]">
          {t.engineSyncingHint}
        </div>
      )}

      {/* SECTION: Dedicated Arabic Patches Catalog Page */}
      {activeSection === "arabic" ? (
        <ArabicPatchesView
          t={t}
          catalog={arabicCatalog}
          loading={loadingArabic}
          games={games}
          installedManifests={installedArabic}
          busyPatchKey={busyArabicKey}
          onRefresh={() => void loadArabicCatalog(true)}
          onInstallEntry={(entry, root) =>
            void handleInstallArabicEntry(entry, root)
          }
          onRunInstaller={(entry, root) =>
            void handleRunArabicInstaller(entry, root)
          }
          onUninstallPatch={(key) => void handleUninstallArabic(key)}
          onInstallLocalPatch={() => void handleInstallLocalArabic()}
          onOpenExternal={(url) => {
            api.openExternalUrl(url).catch((e) => pushToast("err", String(e)));
          }}
        />
      ) : !selectedGame ? (
        <GameLibraryView
          t={t}
          games={games}
          artworks={artworks}
          analyses={analyses}
          optiStatuses={optiStatuses}
          mfgStatuses={mfgStatuses}
          scanning={scanning}
          restoringAll={restoringAll}
          hasAnyModified={
            Object.values(analyses).some((a) => a.installed) ||
            Object.values(optiStatuses).some((s) => s.installed) ||
            Object.values(mfgStatuses).some((s) => s.installed)
          }
          customScanDirs={boot.customScanDirs}
          onOpenGame={(id) => void handleOpenGame(id)}
          onScanGames={handleScanGames}
          onAddFolder={handlePickFolder}
          onAddCustomScanDir={handleAddCustomScanDir}
          onRemoveCustomScanDir={handleRemoveCustomScanDir}
          onRestoreAll={() => void handleRestoreAllGames()}
        />
      ) : (
        /* VIEW 2: Game Detail Workspace (Hero Banner + 2 Clean Mode Tabs) */
        <div className="flex-1 overflow-y-auto">
          {/* Widescreen Game Hero Banner seamlessly masked into canvas */}
          <div className="relative h-52 w-full bg-[#0f0f10] overflow-hidden border-b border-white/[0.08]">
            {(selectedArtwork?.heroDataUri || selectedArtwork?.coverDataUri) && (
              <img
                src={
                  selectedArtwork.heroDataUri ??
                  selectedArtwork.coverDataUri ??
                  ""
                }
                alt=""
                className={`w-full h-full object-cover object-center ${
                  isBlocked ? "grayscale-[65%] opacity-35" : "opacity-45"
                }`}
              />
            )}
            <div className="absolute inset-0 bg-gradient-to-t from-[#141415] via-[#141415]/60 to-[#0f0f10]/40" />

            <div className="absolute inset-0 max-w-[1040px] mx-auto px-8 py-6 flex flex-col justify-between">
              <div>
                <button
                  type="button"
                  onClick={() => setActiveGameId(null)}
                  className="inline-flex items-center gap-2 h-8 px-3 rounded-lg bg-[#141415]/75 hover:bg-[#141415] border border-white/[0.12] text-[13px] font-medium text-[#ededed] transition-colors cursor-pointer"
                >
                  <ArrowLeft
                    className="w-4 h-4 icon-directional"
                    strokeWidth={1.6}
                  />
                  <span>{t.backToLibrary}</span>
                </button>
              </div>

              <div className="flex items-end justify-between gap-4 flex-wrap">
                <div className="space-y-1">
                  <h1 className="text-[28px] font-semibold leading-[1.25] text-[#ededed]">
                    <bdi>{selectedGame.name}</bdi>
                  </h1>
                  <div className="flex items-center gap-2.5 text-[14px] text-[#a1a1a6]">
                    <span>
                      {t.sourceLabels[selectedGame.source] ??
                        selectedGame.source}
                    </span>
                    <span className="text-white/20">•</span>
                    {isBlocked ? (
                      <span className="text-[#f29ca0]">{t.blockedBadge}</span>
                    ) : selectedAnalysis?.installed ||
                      (activeGameId && optiStatuses[activeGameId]?.installed) ||
                      (activeGameId && mfgStatuses[activeGameId]?.installed) ? (
                      <span className="text-[#4cc38a]">
                        {selectedAnalysis?.installedExternal
                          ? t.installedExternalBadge
                          : t.installedBadge}
                      </span>
                    ) : (
                      <span>{t.notInstalledBadge}</span>
                    )}
                  </div>
                </div>

                {!isBlocked &&
                  (selectedAnalysis?.installed ||
                    (activeGameId && mfgStatuses[activeGameId]?.installed) ||
                    (activeGameId && optiStatuses[activeGameId]?.installed)) &&
                  selectedAnalysis && (
                    <button
                      type="button"
                      onClick={() => api.launchGame(selectedAnalysis.exePath)}
                      className="h-9 px-4 rounded-lg bg-[#ededed] hover:bg-white text-[#141415] text-[14px] font-medium flex items-center gap-2 transition-colors cursor-pointer"
                    >
                      <Play className="w-3.5 h-3.5" strokeWidth={2} />
                      <span>{t.launchGame}</span>
                    </button>
                  )}
              </div>
            </div>
          </div>

          {/* Detail Body */}
          <div className="max-w-[1040px] mx-auto px-8 py-7 space-y-7">
            {isBlocked ? (
              /* Editorial Anti-Cheat Lock Notice (calm, zero icon clutter) */
              <section className="max-w-xl space-y-4">
                <h2 className="text-[20px] font-medium text-[#ededed]">
                  {t.antiCheatBlockedTitle}
                </h2>
                <p className="text-[15px] text-[#a1a1a6] leading-[1.75]">
                  {t.antiCheatBlockedBody}
                </p>
                {blockedNames.length > 0 && (
                  <div className="pt-2 flex items-center gap-2.5 flex-wrap">
                    <span className="text-[13px] text-[#7e7e85]">
                      {t.antiCheatDetectedLabel}:
                    </span>
                    {blockedNames.map((name) => (
                      <bdi
                        key={name}
                        dir="ltr"
                        className="font-mono-data text-[13px] px-2.5 py-0.5 rounded-md bg-[#e5484d]/12 border border-[#e5484d]/35 text-[#f29ca0]"
                      >
                        {name}
                      </bdi>
                    ))}
                  </div>
                )}
                <p className="text-[13px] text-[#7e7e85] pt-2 border-t border-white/[0.08]">
                  {t.antiCheatSafeNote}
                </p>
              </section>
            ) : !selectedAnalysis ? (
              <div className="py-10 text-[14px] text-[#a1a1a6]">...</div>
            ) : (
              <>
                {/* Primary Feature Tabs ordered smartly by GPU */}
                <div className="flex items-center gap-8 border-b border-white/[0.08]">
                  {(boot.system.gpuFamily === "nvidiaRtx"
                    ? ([
                        ["frameGen", t.tabFrameGen],
                        ["optiscaler", t.tabOptiScaler],
                        ["swapper", t.tabDlssSwapper],
                      ] as const)
                    : ([
                        ["optiscaler", t.tabOptiScaler],
                        ["swapper", t.tabDlssSwapper],
                        ["frameGen", t.tabFrameGen],
                      ] as const)
                  ).map(([tabKey, tabLabel]) => (
                    <button
                      key={tabKey}
                      type="button"
                      onClick={() => setActiveTab(tabKey)}
                      className={`pb-3 text-[15px] border-b-2 transition-colors cursor-pointer ${
                        activeTab === tabKey
                          ? "border-[#76b900] text-[#ededed] font-semibold"
                          : "border-transparent text-[#a1a1a6] hover:text-[#ededed]"
                      }`}
                    >
                      <bdi dir="ltr">{tabLabel}</bdi>
                    </button>
                  ))}
                </div>

                {activeTab === "optiscaler" ? (
                  <OptiScalerTab
                    t={t}
                    gpuFamily={boot.system.gpuFamily}
                    status={optiStatuses[selectedGame.id] ?? null}
                    config={optiConfig}
                    busy={busyAction}
                    onChangeConfig={setOptiConfig}
                    onInstall={() => void handleInstallOptiScaler()}
                    onUninstall={() => void handleUninstallOptiScaler()}
                    onOpenFolder={() => api.openFolder(selectedAnalysis.exeDir)}
                  />
                ) : activeTab === "swapper" ? (
                  <DlssSwapperTab
                    t={t}
                    dlls={gameDlls[selectedGame.id] ?? []}
                    manifest={manifest}
                    loadingManifest={loadingManifest}
                    swappingKind={swappingKind}
                    dlssPreset={dlssPresets[selectedGame.id] ?? null}
                    savingPreset={savingPreset}
                    onRefreshManifest={() => void loadManifest(true)}
                    onSwap={handleSwapDll}
                    onRestore={handleRestoreDll}
                    onChangeDlssPreset={(preset) =>
                      void handleChangeDlssPreset(preset)
                    }
                  />
                ) : (
                  /* Asymmetric 2-Column Frame Gen Workspace */
                  <div className="grid grid-cols-1 lg:grid-cols-[1fr_290px] gap-8 items-start">
                    {/* Main Settings Column */}
                    <div className="space-y-7 min-w-0">
                      {/* Contextual Notices */}
                      {selectedAnalysis.needsUpgrade && activePackage && (
                        <div className="pb-4 border-b border-white/[0.08] flex items-center justify-between gap-4">
                          <span className="text-[14px] text-[#ededed]">
                            {t.upgradeAvailable} (
                            <bdi dir="ltr" className="font-mono-data">
                              {activePackage.version}
                            </bdi>
                            )
                          </span>
                          <button
                            type="button"
                            disabled={busyAction !== null}
                            onClick={handleUpgrade}
                            className="h-8 px-3.5 rounded-lg bg-[#ededed] hover:bg-white text-[#141415] text-[13px] font-medium cursor-pointer shrink-0"
                          >
                            {t.upgradeNow}
                          </button>
                        </div>
                      )}

                      {selectedAnalysis.dlssgGeneration === "genA" && (
                        <div className="p-4 rounded-xl bg-[#1a1a1c] border border-[#e0a346]/35 space-y-3">
                          <p className="text-[14px] text-[#e9c486] leading-[1.65]">
                            {t.genAUpgradeNote}
                          </p>
                          {selectedAnalysis.dlssgPath &&
                            !selectedAnalysis.installed && (
                              <label className="flex items-center gap-2.5 text-[14px] text-[#ededed] cursor-pointer">
                                <input
                                  type="checkbox"
                                  checked={upgradeGenARuntime}
                                  onChange={(e) =>
                                    setUpgradeGenARuntime(e.target.checked)
                                  }
                                  className="accent-[#76b900] w-4 h-4"
                                />
                                <span>{t.genAUpgradeToggle}</span>
                              </label>
                            )}
                        </div>
                      )}

                      {selectedAnalysis.graphicsApi === "vulkanOnly" && (
                        <p className="text-[14px] text-[#e9c486]">
                          {t.vulkanWarning}
                        </p>
                      )}

                      {selectedAnalysis.legacyProxies.length > 0 && (
                        <p className="text-[14px] text-[#e9c486]">
                          {t.legacyCleanupNotice}
                        </p>
                      )}

                      {/* RTX 5000 Native Driver Multi-Frame Gen Override */}
                      {boot.system.gpuTier === "rtx50Blackwell" && (
                        <section className="p-4 rounded-xl bg-[#1a1a1c] border border-[#76b900]/35 space-y-3">
                          <div className="space-y-1">
                            <div className="text-[14px] font-semibold text-[#ededed]">
                              {t.rtx50MfgCardTitle}
                            </div>
                            <p className="text-[13px] text-[#a1a1a6] leading-[1.6]">
                              {t.rtx50MfgCardDesc}
                            </p>
                          </div>
                          <div className="grid grid-cols-4 gap-1.5 p-1 rounded-xl bg-[#141415] border border-white/[0.08]">
                            {(
                              [
                                { val: "default", label: t.rtx50MfgDefault },
                                { val: "x2", label: "2X" },
                                { val: "x3", label: "3X" },
                                { val: "x4", label: "4X" },
                              ] as const
                            ).map((opt) => {
                              const currentMode =
                                dlssMfgOverrides[selectedGame.id]?.mode ??
                                "default";
                              const active = currentMode === opt.val;
                              return (
                                <button
                                  key={opt.val}
                                  type="button"
                                  disabled={savingMfgOverride}
                                  onClick={() =>
                                    void handleChangeDlssMfgDriver(opt.val)
                                  }
                                  className={`h-9 rounded-lg text-[13px] font-medium transition-colors cursor-pointer disabled:opacity-45 ${
                                    active
                                      ? "bg-[#76b900] text-[#0c1106] font-semibold"
                                      : "text-[#a1a1a6] hover:text-[#ededed]"
                                  }`}
                                >
                                  <bdi>{opt.label}</bdi>
                                </button>
                              );
                            })}
                          </div>
                          <p className="text-[12px] text-[#7e7e85]">
                            {t.rtx50MfgProxyHint}
                          </p>
                        </section>
                      )}

                      {/* RTX 4000 Dedicated Universal MFG Unlocker (3X / 4X / 6X) */}
                      {boot.system.gpuTier === "rtx40Ada" && (() => {
                        const mfgSt = mfgStatuses[selectedGame.id];
                        const isMfgInstalled = Boolean(mfgSt?.installed);
                        const proxyOptions = mfgSt?.availableProxies?.length
                          ? mfgSt.availableProxies
                          : [
                              "version.dll",
                              "winmm.dll",
                              "dinput8.dll",
                              "winhttp.dll",
                              "dxgi.dll",
                              "d3d12.dll",
                            ];
                        const proxyChanged =
                          isMfgInstalled &&
                          mfgSt?.activeProxy &&
                          mfgSt.activeProxy !== mfgProxy;
                        return (
                          <section className="p-5 rounded-xl bg-[#1a1a1c] border border-[#76b900]/40 space-y-4">
                            <div className="flex items-start justify-between gap-3 flex-wrap">
                              <div className="space-y-1">
                                <div className="text-[15px] font-semibold text-[#ededed]">
                                  {t.rtx40MfgCardTitle}
                                </div>
                                <p className="text-[13px] text-[#a1a1a6] leading-[1.6]">
                                  {t.rtx40MfgCardDesc}
                                </p>
                              </div>
                              {isMfgInstalled && (
                                <span className="px-2.5 py-1 rounded-lg bg-[#4cc38a]/15 border border-[#4cc38a]/35 text-[12px] font-medium text-[#8ce0b7] shrink-0">
                                  <bdi dir="ltr" className="font-mono-data">
                                    v{mfgSt?.installedVersion ?? "1.8"} ·{" "}
                                    {mfgSt?.activeProxy}
                                  </bdi>
                                </span>
                              )}
                            </div>

                            <div className="flex items-end gap-3 flex-wrap">
                              <div className="space-y-1.5 min-w-[180px]">
                                <label className="block text-[12px] text-[#a1a1a6]">
                                  {t.rtx40MfgProxyLabel}
                                </label>
                                <select
                                  value={mfgProxy}
                                  disabled={busyAction !== null}
                                  onChange={(e) => setMfgProxy(e.target.value)}
                                  className="w-full h-10 px-3 rounded-lg bg-[#141415] border border-white/[0.1] font-mono-data text-[13px] text-[#ededed]"
                                >
                                  {proxyOptions.map((p) => (
                                    <option key={p} value={p}>
                                      {p}
                                    </option>
                                  ))}
                                </select>
                              </div>

                              <button
                                type="button"
                                disabled={busyAction !== null}
                                onClick={() => void handleInstallMfgUnlocker()}
                                className="h-10 px-4 rounded-xl bg-[#76b900] hover:bg-[#85cf00] disabled:opacity-45 text-[#0c1106] font-semibold text-[14px] transition-colors cursor-pointer"
                              >
                                {busyAction === "mfgInstall"
                                  ? t.rtx40MfgInstalling
                                  : proxyChanged
                                    ? t.rtx40MfgSwitchProxyAction
                                    : isMfgInstalled
                                      ? t.applyConfigAction
                                      : t.rtx40MfgInstallAction}
                              </button>

                              {isMfgInstalled && (
                                <button
                                  type="button"
                                  disabled={busyAction !== null}
                                  onClick={() =>
                                    void handleUninstallMfgUnlocker()
                                  }
                                  className="h-10 px-4 rounded-xl bg-transparent hover:bg-[#e5484d]/12 border border-[#e5484d]/35 text-[14px] font-medium text-[#f29ca0] transition-colors cursor-pointer"
                                >
                                  {busyAction === "mfgUninstall"
                                    ? t.uninstalling
                                    : t.rtx40MfgUninstallAction}
                                </button>
                              )}
                            </div>

                            <div className="pt-2 border-t border-white/[0.06] space-y-1 text-[12px]">
                              <p className="text-[#ededed]">
                                {t.rtx40MfgBackspaceHint}
                              </p>
                              <p className="text-[#7e7e85]">
                                {t.rtx40MfgCredit}
                              </p>
                            </div>
                          </section>
                        );
                      })()}

                      {/* Flat Hairline Radio List for Mode (breaks AI 3-equal-card template) */}
                      <section className="space-y-3">
                        <h2 className="text-[14px] font-medium text-[#a1a1a6]">
                          {t.modeSectionTitle}
                        </h2>
                        <div className="divide-y divide-white/[0.08] border-y border-white/[0.08]">
                          {(
                            [
                              [
                                "recommended",
                                t.presetRecommended,
                                t.presetRecommendedDesc,
                                false,
                              ],
                              [
                                "maxPerformance",
                                t.presetMaxPerf,
                                t.presetMaxPerfDesc,
                                false,
                              ],
                              [
                                "xess4x",
                                t.presetXess,
                                t.presetXessDesc,
                                !caps.hasXefg,
                              ],
                            ] as const
                          ).map(([key, title, desc, disabled]) => {
                            const selected = activePreset === key;
                            return (
                              <button
                                key={key}
                                type="button"
                                disabled={disabled}
                                onClick={() => handleApplyPreset(key)}
                                className="w-full text-start py-4 flex items-center justify-between gap-4 hover:bg-white/[0.02] transition-colors cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                              >
                                <div className="space-y-0.5">
                                  <div className="text-[15px] font-medium text-[#ededed]">
                                    {title}
                                  </div>
                                  <div className="text-[13px] text-[#a1a1a6]">
                                    {desc}
                                  </div>
                                </div>
                                <span
                                  className={`w-4 h-4 rounded-full border shrink-0 flex items-center justify-center ${
                                    selected
                                      ? "border-[#76b900]"
                                      : "border-white/25"
                                  }`}
                                >
                                  {selected && (
                                    <span className="w-2 h-2 rounded-full bg-[#76b900]" />
                                  )}
                                </span>
                              </button>
                            );
                          })}
                        </div>
                      </section>

                      {/* Frame Multiplier Strip */}
                      <section className="space-y-3">
                        <div className="flex items-center justify-between">
                          <h2 className="text-[14px] font-medium text-[#a1a1a6]">
                            {t.multiplierLabel}
                          </h2>
                          <bdi
                            dir="ltr"
                            className="font-mono-data text-[12px] text-[#7e7e85]"
                          >
                            {config.engine}
                          </bdi>
                        </div>
                        <div className="grid grid-cols-6 gap-1.5 p-1 rounded-xl bg-[#1a1a1c] border border-white/[0.08]">
                          {[
                            { val: 0, label: t.gameDefault },
                            { val: 1, label: "2X" },
                            { val: 2, label: "3X" },
                            { val: 3, label: "4X" },
                            { val: 4, label: "5X" },
                            { val: 5, label: "6X" },
                          ].map((opt) => {
                            const disabled = isXess && opt.val > 3;
                            const active =
                              config.maxGeneratedFrames === opt.val;
                            return (
                              <button
                                key={opt.val}
                                type="button"
                                disabled={disabled}
                                onClick={() => {
                                  setConfig({
                                    ...config,
                                    maxGeneratedFrames: opt.val,
                                  });
                                  setActivePreset("custom");
                                }}
                                className={`h-9 rounded-lg text-[14px] font-medium transition-colors cursor-pointer disabled:opacity-30 disabled:cursor-not-allowed ${
                                  active
                                    ? "bg-[#76b900] text-[#0c1106] font-semibold"
                                    : "text-[#a1a1a6] hover:text-[#ededed]"
                                }`}
                              >
                                <bdi>{opt.label}</bdi>
                              </button>
                            );
                          })}
                        </div>
                      </section>

                      {/* Collapsed Advanced Panel */}
                      <AdvancedPanel
                        t={t}
                        game={selectedGame}
                        analysis={selectedAnalysis}
                        config={config}
                        caps={caps}
                        gpuTier={boot.system.gpuTier}
                        selectedProxy={selectedProxy}
                        allowBackupForeign={allowBackupForeign}
                        busy={busyAction !== null}
                        onSelectProxy={setSelectedProxy}
                        onToggleAllowBackup={setAllowBackupForeign}
                        onSwitchNextProxy={handleSwitchNextProxy}
                        onChangeConfig={(next) => {
                          setConfig(next);
                          setActivePreset("custom");
                        }}
                        onChangeExe={handleChangeExe}
                        onOpenFolder={() =>
                          api.openFolder(selectedAnalysis.exeDir)
                        }
                        onInspectLog={handleInspectLog}
                        onRemoveManualGame={handleRemoveManualGame}
                      />
                    </div>

                    {/* Side Action & Summary Rail (asymmetric balance) */}
                    <aside className="rounded-xl bg-[#1a1a1c] border border-white/[0.08] p-5 space-y-5 lg:sticky lg:top-6">
                      <div className="space-y-2.5">
                        <button
                          type="button"
                          disabled={
                            busyAction !== null ||
                            (!selectedProxy && !selectedAnalysis.installed)
                          }
                          onClick={handlePrimaryAction}
                          className="w-full h-11 rounded-xl bg-[#76b900] hover:bg-[#85cf00] disabled:opacity-45 text-[#0c1106] font-semibold text-[15px] transition-colors cursor-pointer"
                        >
                          {busyAction === "install"
                            ? t.installing
                            : busyAction === "save"
                              ? t.saving
                              : selectedAnalysis.installed
                                ? t.applyConfigAction
                                : t.installAction}
                        </button>

                        {selectedAnalysis.installed && (
                          <button
                            type="button"
                            disabled={busyAction !== null}
                            onClick={handleUninstall}
                            className="w-full h-10 rounded-xl bg-transparent hover:bg-[#e5484d]/12 border border-[#e5484d]/35 text-[14px] font-medium text-[#f29ca0] transition-colors cursor-pointer"
                          >
                            {busyAction === "uninstall"
                              ? t.uninstalling
                              : t.uninstallAction}
                          </button>
                        )}
                      </div>

                      <div className="pt-4 border-t border-white/[0.08] space-y-3 text-[13px]">
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-[#7e7e85]">
                            {t.summaryProxy}
                          </span>
                          <bdi
                            dir="ltr"
                            className="font-mono-data text-[#ededed]"
                          >
                            {selectedProxy || "—"}
                          </bdi>
                        </div>
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-[#7e7e85]">
                            {t.summaryPackage}
                          </span>
                          <bdi
                            dir="ltr"
                            className="font-mono-data text-[#ededed]"
                          >
                            {activePackage?.version ?? "—"}
                          </bdi>
                        </div>
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-[#7e7e85]">
                            {t.summaryApi}
                          </span>
                          <bdi dir="ltr" className="text-[#a1a1a6]">
                            {selectedAnalysis.graphicsApi === "d3d12"
                              ? "DirectX 12"
                              : selectedAnalysis.graphicsApi === "vulkanOnly"
                                ? "Vulkan"
                                : "Auto"}
                          </bdi>
                        </div>
                        {(config.spoofArchToGame !== "Auto" ||
                          config.spoofArchValue !== "Auto") && (
                          <div className="flex items-center justify-between gap-2">
                            <span className="text-[#7e7e85]">
                              {t.summarySpoofArch}
                            </span>
                            <bdi
                              dir="ltr"
                              className="font-mono-data text-[#76b900]"
                            >
                              {config.spoofArchToGame === "0"
                                ? "Off"
                                : config.spoofArchValue}
                            </bdi>
                          </div>
                        )}
                      </div>
                    </aside>
                  </div>
                )}
              </>
            )}
          </div>
        </div>
      )}

      {/* Drag & Drop Overlay */}
      {dragging && (
        <div className="fixed inset-0 z-50 bg-[#141415]/90 border-2 border-dashed border-[#76b900] m-4 rounded-2xl flex flex-col items-center justify-center gap-2 pointer-events-none">
          <div className="text-[18px] font-semibold text-[#ededed]">
            {t.dropOverlayTitle}
          </div>
          <div className="text-[14px] text-[#a1a1a6]">{t.dropOverlaySub}</div>
        </div>
      )}

      {showSupport && (
        <SupportModal
          t={t}
          onOpenExternal={(url) => {
            api.openExternalUrl(url).catch((e) => pushToast("err", String(e)));
          }}
          onClose={() => setShowSupport(false)}
        />
      )}

      {logDiag && (
        <LogDrawer
          t={t}
          diag={logDiag}
          onRefresh={handleInspectLog}
          onSwitchNextProxy={async () => {
            setLogDiag(null);
            await handleSwitchNextProxy();
          }}
          onEnableLevel2={handleEnableLevel2}
          onClose={() => setLogDiag(null)}
        />
      )}

      {toast && (
        <div
          className={`fixed bottom-5 inset-x-0 mx-auto w-fit max-w-md z-50 px-4 py-2.5 rounded-xl border text-[14px] font-medium shadow-lg ${
            toast.kind === "ok"
              ? "bg-[#1a1a1c] border-[#4cc38a]/45 text-[#8ce0b7]"
              : "bg-[#1a1a1c] border-[#e5484d]/45 text-[#f29ca0]"
          }`}
        >
          {toast.text}
        </div>
      )}
    </div>
  );
}
