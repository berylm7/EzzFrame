import { useEffect, useMemo, useState } from "react";
import {
  Archive,
  ArrowLeft,
  Check,
  ChevronRight,
  Download,
  FolderOpen,
  Layers,
  RefreshCw,
  RotateCcw,
  Search,
  ShieldCheck,
  Upload,
} from "lucide-react";
import { api } from "../api";
import type { Dictionary } from "../i18n";
import type {
  GameEntry,
  ResolvedSavePath,
  SaveFileCatalog,
  SaveFileEntry,
  SaveFileManifest,
} from "../types";

interface SaveFilesViewProps {
  t: Dictionary;
  catalog: SaveFileCatalog | null;
  loading: boolean;
  games: GameEntry[];
  installedManifests: SaveFileManifest[];
  busySaveKey: string | null;
  resetSignal?: number;
  onRefresh: () => void;
  onInstallEntry: (
    entry: SaveFileEntry,
    resolvedDir: string | null,
    matchedGameId: string | null
  ) => void;
  onRestoreSave: (saveKey: string) => void;
  onInstallLocalSave: () => void;
  onExportLocalSave: () => void;
  onExportGameSave: (gameName: string, detectedDir: string | null) => void;
  onInstallLocalSaveForGame: (
    gameName: string,
    detectedDir: string | null
  ) => void;
  onOpenFolder: (path: string) => void;
  onOpenExternal: (url: string) => void;
}

function normalizeDirPath(p: string | null | undefined): string {
  if (!p) return "";
  return p.trim().replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();
}

interface SaveGameGroup {
  groupKey: string;
  name: string;
  steamAppId: string | null;
  coverUrl: string | null;
  entries: SaveFileEntry[];
}

function normalizeName(s: string): string {
  return s.toLowerCase().replace(/[^a-z0-9]/g, "");
}

function getGameGroupKey(entry: SaveFileEntry): string {
  const sid = entry.steamAppId?.trim();
  if (sid && /^\d+$/.test(sid)) return `steam:${sid}`;
  const norm = normalizeName(entry.name);
  return norm ? `name:${norm}` : `id:${entry.id}`;
}

function getSafeCoverSrc(
  coverUrl: string | null | undefined,
  steamAppId: string | null | undefined
): string | null {
  const safeCoverUrl =
    coverUrl && coverUrl.trim().startsWith("https://") ? coverUrl.trim() : null;
  const safeSteamId =
    steamAppId && /^\d+$/.test(steamAppId.trim()) ? steamAppId.trim() : null;
  return (
    safeCoverUrl ||
    (safeSteamId
      ? `https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/${safeSteamId}/header.jpg`
      : null)
  );
}

export function SaveFilesView({
  t,
  catalog,
  loading,
  games,
  installedManifests,
  busySaveKey,
  resetSignal = 0,
  onRefresh,
  onInstallEntry,
  onRestoreSave,
  onInstallLocalSave,
  onExportLocalSave,
  onExportGameSave,
  onInstallLocalSaveForGame,
  onOpenFolder,
  onOpenExternal,
}: SaveFilesViewProps) {
  const [query, setQuery] = useState("");
  const [chapterQuery, setChapterQuery] = useState("");
  const [activeGroupKey, setActiveGroupKey] = useState<string | null>(null);
  const [failedCovers, setFailedCovers] = useState<Record<string, boolean>>({});
  const [resolvedPaths, setResolvedPaths] = useState<
    Record<string, ResolvedSavePath>
  >({});

  // Reset to main games grid when user re-clicks Save Files in TopBar
  useEffect(() => {
    if (resetSignal > 0) {
      setActiveGroupKey(null);
      setChapterQuery("");
    }
  }, [resetSignal]);

  // Allow Escape key to return from game detail to games grid
  useEffect(() => {
    if (!activeGroupKey) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setActiveGroupKey(null);
        setChapterQuery("");
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [activeGroupKey]);

  const manifestMap = useMemo(() => {
    const map = new Map<string, SaveFileManifest>();
    for (const m of installedManifests) {
      map.set(m.saveKey, m);
    }
    return map;
  }, [installedManifests]);

  const findInstalledGame = (
    name: string,
    steamAppId: string | null
  ): GameEntry | null => {
    if (steamAppId) {
      const byId = games.find((g) => g.steamAppId === steamAppId);
      if (byId) return byId;
    }
    const target = normalizeName(name);
    if (!target) return null;
    return games.find((g) => normalizeName(g.name) === target) ?? null;
  };

  // Group flat catalog entries into one card per game
  const gameGroups = useMemo<SaveGameGroup[]>(() => {
    const groups: SaveGameGroup[] = [];
    const byKey = new Map<string, SaveGameGroup>();
    for (const entry of catalog?.saves ?? []) {
      const key = getGameGroupKey(entry);
      const existing = byKey.get(key);
      if (existing) {
        existing.entries.push(entry);
        if (!existing.coverUrl && entry.coverUrl) {
          existing.coverUrl = entry.coverUrl;
        }
        if (!existing.steamAppId && entry.steamAppId) {
          existing.steamAppId = entry.steamAppId;
        }
      } else {
        const group: SaveGameGroup = {
          groupKey: key,
          name: entry.name,
          steamAppId: entry.steamAppId ?? null,
          coverUrl: entry.coverUrl ?? null,
          entries: [entry],
        };
        byKey.set(key, group);
        groups.push(group);
      }
    }
    return groups;
  }, [catalog]);

  // Auto-resolve save directories (deduplicated by savePath + steamAppId)
  useEffect(() => {
    const entries = catalog?.saves ?? [];
    if (entries.length === 0) return;
    let cancelled = false;

    const templateToEntries = new Map<
      string,
      {
        savePath: string;
        steamAppId: string | null;
        rootDir: string | null;
        ids: string[];
      }
    >();

    for (const entry of entries) {
      const sp = entry.savePath?.trim();
      if (!sp) continue;
      const matched =
        (entry.steamAppId
          ? games.find((g) => g.steamAppId === entry.steamAppId)
          : undefined) ??
        games.find((g) => normalizeName(g.name) === normalizeName(entry.name));
      const cacheKey = `${sp}||${entry.steamAppId ?? ""}||${matched?.rootDir ?? ""}`;
      const bucket = templateToEntries.get(cacheKey);
      if (bucket) {
        bucket.ids.push(entry.id);
      } else {
        templateToEntries.set(cacheKey, {
          savePath: sp,
          steamAppId: entry.steamAppId ?? null,
          rootDir: matched?.rootDir ?? null,
          ids: [entry.id],
        });
      }
    }

    for (const bucket of templateToEntries.values()) {
      api
        .resolveSavePath(bucket.savePath, bucket.steamAppId, bucket.rootDir)
        .then((res) => {
          if (cancelled) return;
          setResolvedPaths((prev) => {
            const next = { ...prev };
            for (const id of bucket.ids) {
              next[id] = res;
            }
            return next;
          });
        })
        .catch(() => {});
    }

    return () => {
      cancelled = true;
    };
  }, [catalog, games]);

  const activeGroup = useMemo(
    () =>
      activeGroupKey
        ? gameGroups.find((g) => g.groupKey === activeGroupKey) ?? null
        : null,
    [activeGroupKey, gameGroups]
  );

  const filteredGroups = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return gameGroups;
    return gameGroups.filter(
      (g) =>
        g.name.toLowerCase().includes(q) ||
        g.entries.some(
          (entry) =>
            entry.title.toLowerCase().includes(q) ||
            entry.author.toLowerCase().includes(q) ||
            entry.notes.toLowerCase().includes(q) ||
            entry.tags.some((tag) => tag.toLowerCase().includes(q))
        )
    );
  }, [gameGroups, query]);

  const localOnlyManifests = installedManifests.filter(
    (m) => !(catalog?.saves ?? []).some((e) => e.id === m.saveKey)
  );

  const formatSaveCount = (count: number) =>
    count === 1 ? t.savesCountSingle : `${count} ${t.savesCountMany}`;

  // =========================================================================
  // LEVEL 2: Inside a selected game — Chapter / Save Files list
  // =========================================================================
  if (activeGroup) {
    const matchedGame = findInstalledGame(
      activeGroup.name,
      activeGroup.steamAppId
    );
    const rawCover = getSafeCoverSrc(
      activeGroup.coverUrl,
      activeGroup.steamAppId
    );
    const coverSrc = failedCovers[activeGroup.groupKey] ? null : rawCover;

    const firstResolved =
      activeGroup.entries
        .map((e) => resolvedPaths[e.id])
        .find((r) => r?.resolvedDir) ?? null;

    const resolvedDirKey = normalizeDirPath(firstResolved?.resolvedDir);
    const activeInstalledManifest =
      activeGroup.entries
        .map((e) => manifestMap.get(e.id))
        .find((m): m is SaveFileManifest => Boolean(m)) ??
      (resolvedDirKey
        ? installedManifests.find(
            (m) => normalizeDirPath(m.targetDir) === resolvedDirKey
          ) ?? null
        : null);

    const installedCount = activeInstalledManifest ? 1 : 0;

    const firstInstalledDir = activeInstalledManifest?.targetDir ?? null;
    const primaryFolder =
      firstInstalledDir ??
      (firstResolved?.exists ? firstResolved.resolvedDir : null);
    const effectiveTargetDir =
      firstInstalledDir ?? firstResolved?.resolvedDir ?? null;

    const hasSteamCloudWarning = activeGroup.entries.some(
      (e) => e.steamCloudWarning
    );

    const cq = chapterQuery.trim().toLowerCase();
    const visibleEntries = cq
      ? activeGroup.entries.filter(
          (entry) =>
            entry.title.toLowerCase().includes(cq) ||
            entry.notes.toLowerCase().includes(cq) ||
            entry.author.toLowerCase().includes(cq) ||
            entry.tags.some((tag) => tag.toLowerCase().includes(cq))
        )
      : activeGroup.entries;

    return (
      <div dir="ltr" className="flex-1 overflow-y-auto">
        <div dir="rtl" className="min-h-full flex flex-col">
          {/* Widescreen Game Hero Banner matching FrameShift detail view */}
          <div className="relative h-48 w-full bg-[#0f0f10] overflow-hidden border-b border-white/[0.08] shrink-0">
            {coverSrc && (
              <img
                src={coverSrc}
                alt={activeGroup.name}
                onError={() =>
                  setFailedCovers((prev) => ({
                    ...prev,
                    [activeGroup.groupKey]: true,
                  }))
                }
                className="w-full h-full object-cover object-center opacity-40"
              />
            )}
            <div className="absolute inset-0 bg-gradient-to-t from-[#141415] via-[#141415]/65 to-[#0f0f10]/45" />

            <div className="absolute inset-0 max-w-[1040px] mx-auto px-8 py-5 flex flex-col justify-between">
              <div className="flex items-center justify-between gap-3">
                <button
                  type="button"
                  onClick={() => {
                    setActiveGroupKey(null);
                    setChapterQuery("");
                  }}
                  className="inline-flex items-center gap-2 h-8 px-3 rounded-lg bg-[#141415]/80 hover:bg-[#141415] border border-white/[0.12] text-[13px] font-medium text-[#ededed] transition-colors cursor-pointer"
                >
                  <ArrowLeft
                    className="w-4 h-4 icon-directional"
                    strokeWidth={1.6}
                  />
                  <span>{t.savesBackToGames}</span>
                </button>

                <button
                  type="button"
                  disabled={loading}
                  onClick={onRefresh}
                  title={t.savesRefresh}
                  aria-label={t.savesRefresh}
                  className="h-8 w-8 rounded-lg bg-[#141415]/80 hover:bg-[#141415] border border-white/[0.12] text-[#a1a1a6] hover:text-[#ededed] flex items-center justify-center transition-colors cursor-pointer disabled:opacity-45"
                >
                  <RefreshCw
                    className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`}
                    strokeWidth={1.6}
                  />
                </button>
              </div>

              <div className="flex items-end justify-between gap-4 flex-wrap">
                <div className="space-y-1.5">
                  <h1 className="text-[26px] font-semibold leading-[1.25] text-[#ededed]">
                    <bdi>{activeGroup.name}</bdi>
                  </h1>
                  <div className="flex items-center gap-2.5 text-[13px] text-[#a1a1a6] flex-wrap">
                    <span className="inline-flex items-center gap-1.5 text-[#ededed]/90">
                      <Layers className="w-3.5 h-3.5 text-[#76b900]" strokeWidth={1.7} />
                      <span>{formatSaveCount(activeGroup.entries.length)}</span>
                    </span>

                    {installedCount > 0 && (
                      <>
                        <span className="text-white/20">•</span>
                        <span className="text-[#7ee0b0] font-medium">
                          {t.savesInstalledBadge}
                        </span>
                      </>
                    )}

                    {firstResolved?.exists ? (
                      <>
                        <span className="text-white/20">•</span>
                        <span className="text-[#ededed]/85">
                          {t.savesPathDetectedBadge}
                        </span>
                      </>
                    ) : matchedGame ? (
                      <>
                        <span className="text-white/20">•</span>
                        <span>{t.arabicDetectedOnPc}</span>
                      </>
                    ) : null}
                  </div>
                </div>

                <div className="flex items-center gap-2 flex-wrap">
                  <button
                    type="button"
                    disabled={busySaveKey !== null}
                    onClick={() =>
                      onExportGameSave(activeGroup.name, primaryFolder)
                    }
                    className="h-9 px-3.5 rounded-lg bg-[#76b900]/15 hover:bg-[#76b900]/25 border border-[#76b900]/40 text-[13px] font-medium text-[#c8ef83] flex items-center gap-2 transition-colors cursor-pointer disabled:opacity-45"
                  >
                    <Archive className="w-4 h-4" strokeWidth={1.7} />
                    <span>
                      {busySaveKey === "export"
                        ? t.savesExporting
                        : t.savesExportMySave}
                    </span>
                  </button>

                  <button
                    type="button"
                    disabled={busySaveKey !== null}
                    onClick={() =>
                      onInstallLocalSaveForGame(
                        activeGroup.name,
                        effectiveTargetDir
                      )
                    }
                    className="h-9 px-3.5 rounded-lg bg-[#141415]/85 hover:bg-[#1a1a1c] border border-white/[0.12] text-[13px] font-medium text-[#ededed] flex items-center gap-2 transition-colors cursor-pointer disabled:opacity-45"
                  >
                    <Upload className="w-3.5 h-3.5 text-[#a1a1a6]" strokeWidth={1.6} />
                    <span>{t.savesInstallFromPc}</span>
                  </button>

                  {primaryFolder && (
                    <button
                      type="button"
                      onClick={() => onOpenFolder(primaryFolder)}
                      title={t.savesOpenFolder}
                      aria-label={t.savesOpenFolder}
                      className="h-9 px-3 rounded-lg bg-[#141415]/85 hover:bg-[#1a1a1c] border border-white/[0.12] text-[13px] font-medium text-[#ededed] flex items-center gap-2 transition-colors cursor-pointer"
                    >
                      <FolderOpen className="w-4 h-4 text-[#a1a1a6]" strokeWidth={1.6} />
                      <span className="hidden sm:inline">{t.savesOpenFolder}</span>
                    </button>
                  )}
                </div>
              </div>
            </div>
          </div>

          {/* Detail Body */}
          <div className="flex-1 w-full max-w-[1040px] mx-auto px-8 py-7 space-y-5">
            {/* Active Backup & One-Click Restore Banner */}
            {activeInstalledManifest ? (
              <div className="p-4 rounded-xl bg-[#4cc38a]/[0.08] border border-[#4cc38a]/30 flex items-center justify-between gap-4 flex-wrap">
                <div className="flex items-start gap-3 min-w-0 flex-1">
                  <ShieldCheck
                    className="w-5 h-5 text-[#7ee0b0] shrink-0 mt-0.5"
                    strokeWidth={1.8}
                  />
                  <div className="space-y-1 min-w-0">
                    <div className="text-[14px] font-semibold text-[#ededed]">
                      {activeInstalledManifest.backupZipPath
                        ? t.savesBackupReadyTitle
                        : t.savesInstalledNoBackupTitle}
                    </div>
                    <p className="text-[13px] text-[#a1a1a6] leading-[1.6]">
                      {(activeInstalledManifest.backupZipPath
                        ? t.savesBackupReadyDesc
                        : t.savesInstalledNoBackupDesc
                      ).replace(
                        "{title}",
                        activeInstalledManifest.saveTitle ||
                          activeInstalledManifest.gameName
                      )}
                    </p>
                  </div>
                </div>

                <button
                  type="button"
                  disabled={busySaveKey !== null}
                  onClick={() => onRestoreSave(activeInstalledManifest.saveKey)}
                  className="h-9 px-4 rounded-lg bg-[#e5484d]/15 hover:bg-[#e5484d]/25 border border-[#e5484d]/40 text-[13px] font-medium text-[#f29ca0] flex items-center gap-2 transition-colors cursor-pointer disabled:opacity-45 shrink-0"
                >
                  <RotateCcw className="w-3.5 h-3.5" strokeWidth={1.8} />
                  <span>
                    {busySaveKey === activeInstalledManifest.saveKey
                      ? t.savesRestoring
                      : t.savesRestoreAction}
                  </span>
                </button>
              </div>
            ) : firstResolved?.exists ? (
              <div className="px-4 py-2.5 rounded-xl bg-[#1a1a1c] border border-white/[0.08] flex items-center gap-2.5 text-[13px] text-[#a1a1a6]">
                <ShieldCheck
                  className="w-4 h-4 text-[#76b900] shrink-0"
                  strokeWidth={1.7}
                />
                <span>{t.savesAutoBackupHint}</span>
              </div>
            ) : null}

            {/* Detected path + Steam Cloud notice */}
            {(firstResolved?.resolvedDir || hasSteamCloudWarning) && (
              <div className="space-y-2.5">
                {firstResolved?.resolvedDir && (
                  <div className="px-4 py-2.5 rounded-xl bg-[#1a1a1c] border border-white/[0.08] flex items-center justify-between gap-3 flex-wrap">
                    <span className="text-[12px] text-[#a1a1a6] shrink-0">
                      {t.savesDetectedPathLabel}
                    </span>
                    <bdi
                      dir="ltr"
                      className="font-mono-data text-[12px] text-[#ededed]/85 truncate"
                    >
                      {firstResolved.resolvedDir}
                    </bdi>
                  </div>
                )}

                {hasSteamCloudWarning && (
                  <div className="px-4 py-2.5 rounded-xl bg-[#e0a346]/10 border border-[#e0a346]/25 text-[13px] text-[#f3ca82] leading-[1.6]">
                    {t.savesSteamCloudNote}
                  </div>
                )}
              </div>
            )}

            {/* List Header + optional chapter search */}
            <div className="flex items-center justify-between gap-4 flex-wrap">
              <h2 className="text-[16px] font-medium text-[#ededed]">
                {t.savesAvailableTitle}
              </h2>

              {activeGroup.entries.length > 5 && (
                <div className="relative w-64">
                  <Search
                    className="w-4 h-4 text-[#7e7e85] absolute top-1/2 -translate-y-1/2 start-3 pointer-events-none"
                    strokeWidth={1.5}
                  />
                  <input
                    type="text"
                    value={chapterQuery}
                    onChange={(e) => setChapterQuery(e.target.value)}
                    placeholder={t.savesFilterChapters}
                    className="w-full h-8 ps-9 pe-3 rounded-lg bg-[#1a1a1c] border border-white/[0.08] text-[13px] text-[#ededed] placeholder:text-[#7e7e85] focus:border-white/25 transition-colors"
                  />
                </div>
              )}
            </div>

            {/* Chapter / Save Files List */}
            {visibleEntries.length === 0 ? (
              <div className="rounded-xl bg-[#1a1a1c] border border-white/[0.08] py-12 px-6 text-center text-[14px] text-[#a1a1a6]">
                {t.savesEmptyTitle}
              </div>
            ) : (
            <div className="rounded-xl bg-[#1a1a1c] border border-white/[0.08] divide-y divide-white/[0.08] overflow-hidden">
              {visibleEntries.map((entry, idx) => {
                const installed = manifestMap.get(entry.id);
                const resolved = resolvedPaths[entry.id];
                const effectiveDir =
                  installed?.targetDir ?? resolved?.resolvedDir ?? null;
                const dirExists = installed ? true : Boolean(resolved?.exists);
                const isBusy = busySaveKey === entry.id;
                const slotNum = String(idx + 1).padStart(2, "0");

                return (
                  <div
                    key={entry.id}
                    className="p-4 sm:px-5 flex items-center justify-between gap-4 flex-wrap sm:flex-nowrap hover:bg-white/[0.02] transition-colors"
                  >
                    <div className="flex items-start gap-3.5 min-w-0 flex-1">
                      {/* Chapter / slot number indicator */}
                      <div
                        className={`w-9 h-9 rounded-lg shrink-0 flex items-center justify-center border font-mono-data text-[13px] font-medium mt-0.5 ${
                          installed
                            ? "bg-[#4cc38a]/15 border-[#4cc38a]/40 text-[#7ee0b0]"
                            : "bg-[#141415] border-white/[0.08] text-[#a1a1a6]"
                        }`}
                      >
                        {installed ? (
                          <Check className="w-4 h-4" strokeWidth={2.2} />
                        ) : (
                          slotNum
                        )}
                      </div>

                      {/* Chapter metadata */}
                      <div className="min-w-0 flex-1 space-y-1.5">
                        <div className="flex items-center gap-2 flex-wrap">
                          <h3 className="text-[15px] font-medium text-[#ededed] leading-[1.4]">
                            <bdi>{entry.title || entry.name}</bdi>
                          </h3>
                          {entry.version && (
                            <bdi
                              dir="ltr"
                              className="font-mono-data text-[11px] text-[#7e7e85]"
                            >
                              v{entry.version}
                            </bdi>
                          )}
                          {installed && (
                            <span className="px-2 py-0.5 rounded bg-[#4cc38a]/15 border border-[#4cc38a]/35 text-[11px] font-medium text-[#7ee0b0]">
                              {t.savesInstalledBadge}
                            </span>
                          )}
                        </div>

                        {entry.notes && (
                          <p className="text-[13px] text-[#a1a1a6] leading-[1.6]">
                            {entry.notes}
                          </p>
                        )}

                        <div className="flex items-center gap-2 flex-wrap text-[12px] text-[#7e7e85]">
                          {entry.tags.map((tag) => (
                            <span
                              key={tag}
                              className="px-2 py-0.5 rounded-md bg-white/[0.05] border border-white/[0.08] text-[11px] text-[#a1a1a6]"
                            >
                              <bdi>{tag}</bdi>
                            </span>
                          ))}

                          {entry.author && (
                            <span className="truncate">
                              <bdi>{entry.author}</bdi>
                            </span>
                          )}

                          {entry.sourceUrl && (
                            <>
                              {entry.author && (
                                <span className="text-white/15">•</span>
                              )}
                              <button
                                type="button"
                                onClick={() => onOpenExternal(entry.sourceUrl!)}
                                className="text-[#a1a1a6] hover:text-[#ededed] underline underline-offset-4 decoration-white/20 hover:decoration-white/50 transition-colors cursor-pointer"
                              >
                                {t.savesSourceLink}
                              </button>
                            </>
                          )}
                        </div>
                      </div>
                    </div>

                    {/* Install / Restore action buttons */}
                    <div className="flex items-center gap-2 shrink-0 w-full sm:w-auto justify-end">
                      {installed ? (
                        <button
                          type="button"
                          disabled={busySaveKey !== null}
                          onClick={() => onRestoreSave(entry.id)}
                          className="flex-1 sm:flex-initial h-9 px-3.5 rounded-lg bg-transparent hover:bg-[#e5484d]/10 border border-[#e5484d]/35 text-[13px] font-medium text-[#f29ca0] flex items-center justify-center gap-1.5 transition-colors cursor-pointer disabled:opacity-45"
                        >
                          <RotateCcw className="w-3.5 h-3.5" strokeWidth={1.6} />
                          <span>
                            {isBusy ? t.savesRestoring : t.savesRestoreAction}
                          </span>
                        </button>
                      ) : (
                        <button
                          type="button"
                          disabled={busySaveKey !== null}
                          onClick={() =>
                            onInstallEntry(
                              entry,
                              resolved?.resolvedDir ?? null,
                              matchedGame?.id ?? null
                            )
                          }
                          className={`flex-1 sm:flex-initial h-9 px-4 rounded-lg text-[13px] font-medium flex items-center justify-center gap-1.5 transition-colors cursor-pointer disabled:opacity-45 ${
                            resolved?.resolvedDir
                              ? "bg-[#76b900] hover:bg-[#85cf00] text-[#0c1106] font-semibold"
                              : "bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.08] text-[#ededed]"
                          }`}
                        >
                          <Download className="w-3.5 h-3.5" strokeWidth={1.8} />
                          <span>
                            {isBusy
                              ? t.savesInstalling
                              : resolved?.resolvedDir
                                ? t.savesInstallAction
                                : t.savesPickFolderAndInstall}
                          </span>
                        </button>
                      )}

                      {effectiveDir &&
                        dirExists &&
                        effectiveDir !== primaryFolder && (
                          <button
                            type="button"
                            onClick={() => onOpenFolder(effectiveDir)}
                            title={t.savesOpenFolder}
                            aria-label={t.savesOpenFolder}
                            className="h-9 w-9 shrink-0 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.08] text-[#a1a1a6] hover:text-[#ededed] flex items-center justify-center transition-colors cursor-pointer"
                          >
                            <FolderOpen className="w-4 h-4" strokeWidth={1.5} />
                          </button>
                        )}
                    </div>
                  </div>
                );
              })}
            </div>
            )}
          </div>

          {/* Footer */}
          <footer className="max-w-[1040px] w-full mx-auto px-8 pb-7 pt-4 border-t border-white/[0.08] flex items-center justify-between gap-4 flex-wrap text-[13px] text-[#7e7e85]">
            <p className="leading-[1.65]">{t.savesFooterNotice}</p>
            {catalog?.updatedAt && (
              <bdi dir="ltr" className="font-mono-data text-[12px] text-[#7e7e85]">
                {catalog.updatedAt}
              </bdi>
            )}
          </footer>
        </div>
      </div>
    );
  }

  // =========================================================================
  // LEVEL 1: Main Games Grid — One card per game
  // =========================================================================
  return (
    <div dir="ltr" className="flex-1 overflow-y-auto">
      <div
        dir="rtl"
        className="max-w-[1360px] mx-auto px-8 py-8 space-y-8 flex flex-col min-h-full"
      >
        {/* Page Header */}
        <div className="flex items-end justify-between gap-4 flex-wrap">
          <div className="space-y-1 max-w-2xl">
            <h1 className="text-[24px] font-medium leading-[1.35] text-[#ededed]">
              {t.savesPageTitle}
            </h1>
            <p className="text-[14px] text-[#a1a1a6] leading-[1.65]">
              {t.savesPageSubtitle}
            </p>
          </div>

          <div className="flex items-center gap-2 flex-wrap">
            {gameGroups.length > 0 && (
              <div className="relative w-56">
                <Search
                  className="w-4 h-4 text-[#7e7e85] absolute top-1/2 -translate-y-1/2 start-3 pointer-events-none"
                  strokeWidth={1.5}
                />
                <input
                  type="text"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder={t.savesSearchPlaceholder}
                  className="w-full h-9 ps-9 pe-3 rounded-lg bg-[#1a1a1c] border border-white/[0.08] text-[14px] text-[#ededed] placeholder:text-[#7e7e85] focus:border-white/25 transition-colors"
                />
              </div>
            )}

            <button
              type="button"
              disabled={busySaveKey !== null}
              onClick={onExportLocalSave}
              className="h-9 px-3 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.08] text-[13px] font-medium text-[#ededed] flex items-center gap-1.5 transition-colors cursor-pointer disabled:opacity-45"
            >
              <Archive className="w-3.5 h-3.5 text-[#a1a1a6]" strokeWidth={1.6} />
              <span>{t.savesExportLocal}</span>
            </button>

            <button
              type="button"
              disabled={busySaveKey !== null}
              onClick={onInstallLocalSave}
              className="h-9 px-3 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.08] text-[13px] font-medium text-[#ededed] transition-colors cursor-pointer disabled:opacity-45"
            >
              {t.savesInstallLocal}
            </button>

            <button
              type="button"
              disabled={loading}
              onClick={onRefresh}
              title={t.savesRefresh}
              aria-label={t.savesRefresh}
              className="h-9 w-9 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.08] text-[#a1a1a6] hover:text-[#ededed] flex items-center justify-center transition-colors cursor-pointer disabled:opacity-45"
            >
              <RefreshCw
                className={`w-4 h-4 ${loading ? "animate-spin" : ""}`}
                strokeWidth={1.5}
              />
            </button>
          </div>
        </div>

        {/* Main Content */}
        <div className="flex-1 space-y-8">
          {loading && !catalog ? (
            <div className="py-16 text-[14px] text-[#a1a1a6]">...</div>
          ) : filteredGroups.length === 0 ? (
            <div className="py-20 text-center space-y-2 max-w-lg mx-auto">
              <h2 className="text-[18px] font-medium text-[#ededed]">
                {t.savesEmptyTitle}
              </h2>
              <p className="text-[14px] text-[#a1a1a6] leading-[1.7]">
                {t.savesEmptyDesc}
              </p>
            </div>
          ) : (
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-6">
              {filteredGroups.map((group) => {
                const matchedGame = findInstalledGame(
                  group.name,
                  group.steamAppId
                );
                const groupDirKeys = new Set(
                  group.entries
                    .map((e) => normalizeDirPath(resolvedPaths[e.id]?.resolvedDir))
                    .filter(Boolean)
                );
                const hasInstalled =
                  group.entries.some((e) => manifestMap.has(e.id)) ||
                  installedManifests.some((m) =>
                    groupDirKeys.has(normalizeDirPath(m.targetDir))
                  );
                const hasDetectedPath = group.entries.some(
                  (e) => resolvedPaths[e.id]?.exists
                );
                const rawCover = getSafeCoverSrc(
                  group.coverUrl,
                  group.steamAppId
                );
                const coverSrc = failedCovers[group.groupKey] ? null : rawCover;

                const previewLine =
                  group.entries.length === 1
                    ? group.entries[0].title
                    : group.entries
                        .slice(0, 3)
                        .map((e) => e.title)
                        .filter(Boolean)
                        .join(" • ");

                return (
                  <button
                    key={group.groupKey}
                    type="button"
                    onClick={() => {
                      setActiveGroupKey(group.groupKey);
                      setChapterQuery("");
                    }}
                    className="group text-start rounded-xl overflow-hidden bg-[#1a1a1c] border border-white/[0.08] hover:border-white/[0.22] transition-all flex flex-col cursor-pointer focus-visible:outline-2 focus-visible:outline-[#76b900]"
                  >
                    {/* Game Cover */}
                    <div className="relative aspect-[460/215] w-full bg-[#0f0f10] overflow-hidden">
                      {coverSrc ? (
                        <img
                          src={coverSrc}
                          alt={group.name}
                          onError={() =>
                            setFailedCovers((prev) => ({
                              ...prev,
                              [group.groupKey]: true,
                            }))
                          }
                          className="w-full h-full object-cover group-hover:scale-[1.03] transition-transform duration-300"
                        />
                      ) : (
                        <div className="w-full h-full p-4 flex items-end bg-[#18181b]">
                          <span className="text-[18px] font-medium text-[#ededed]/85 line-clamp-2">
                            <bdi>{group.name}</bdi>
                          </span>
                        </div>
                      )}
                      <div className="absolute inset-x-0 bottom-0 h-16 bg-gradient-to-t from-[#1a1a1c] to-transparent pointer-events-none" />

                      {/* Save count badge */}
                      <span className="absolute top-3 start-3 px-2.5 py-0.5 rounded-md bg-[#141415]/90 border border-white/[0.12] text-[12px] font-medium text-[#ededed] inline-flex items-center gap-1.5">
                        <Layers
                          className="w-3 h-3 text-[#76b900]"
                          strokeWidth={1.8}
                        />
                        <span>{formatSaveCount(group.entries.length)}</span>
                      </span>

                      {/* Status badge */}
                      {hasInstalled ? (
                        <span className="absolute top-3 end-3 px-2.5 py-0.5 rounded-md bg-[#141415]/90 border border-[#4cc38a]/40 text-[12px] font-medium text-[#7ee0b0]">
                          {t.savesInstalledBadge}
                        </span>
                      ) : hasDetectedPath ? (
                        <span className="absolute top-3 end-3 px-2.5 py-0.5 rounded-md bg-[#141415]/90 border border-white/[0.12] text-[12px] font-medium text-[#ededed]">
                          {t.savesPathDetectedBadge}
                        </span>
                      ) : matchedGame ? (
                        <span className="absolute top-3 end-3 px-2.5 py-0.5 rounded-md bg-[#141415]/90 border border-white/[0.12] text-[12px] font-medium text-[#ededed]">
                          {t.arabicDetectedOnPc}
                        </span>
                      ) : null}
                    </div>

                    {/* Card Body */}
                    <div className="p-4 flex-1 w-full flex flex-col justify-between gap-4">
                      <div className="space-y-1.5">
                        <h3 className="text-[16px] font-medium leading-[1.35] text-[#ededed] truncate">
                          <bdi>{group.name}</bdi>
                        </h3>
                        {previewLine && (
                          <p className="text-[13px] text-[#a1a1a6] leading-[1.55] line-clamp-2">
                            <bdi>{previewLine}</bdi>
                          </p>
                        )}
                      </div>

                      <div className="pt-2 border-t border-white/[0.06] flex items-center justify-between text-[13px] font-medium">
                        <span
                          className={
                            hasDetectedPath || hasInstalled
                              ? "text-[#76b900]"
                              : "text-[#ededed]/85 group-hover:text-[#ededed]"
                          }
                        >
                          {t.savesBrowseAction}
                        </span>
                        <ChevronRight
                          className="w-4 h-4 text-[#7e7e85] group-hover:text-[#ededed] icon-directional transition-colors"
                          strokeWidth={1.8}
                        />
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          )}

          {/* Locally installed saves */}
          {localOnlyManifests.length > 0 && (
            <section className="space-y-3 pt-4 border-t border-white/[0.08]">
              <h2 className="text-[15px] font-medium text-[#ededed]">
                {t.savesInstalledLocalTitle}
              </h2>
              <div className="divide-y divide-white/[0.08] border-y border-white/[0.08]">
                {localOnlyManifests.map((m) => (
                  <div
                    key={m.saveKey}
                    className="py-3 flex items-center justify-between gap-4"
                  >
                    <div className="min-w-0 space-y-0.5">
                      <div className="flex items-center gap-2 flex-wrap">
                        <span className="text-[14px] font-medium text-[#ededed] truncate">
                          <bdi>{m.gameName}</bdi>
                        </span>
                        {m.saveTitle && (
                          <span className="text-[12px] text-[#a1a1a6] truncate">
                            • <bdi>{m.saveTitle}</bdi>
                          </span>
                        )}
                        {m.backupZipPath && (
                          <span className="px-2 py-0.5 rounded bg-[#4cc38a]/10 border border-[#4cc38a]/30 text-[11px] text-[#7ee0b0]">
                            {t.savesBackupNote}
                          </span>
                        )}
                      </div>
                      <div className="font-mono-data text-[12px] text-[#7e7e85] truncate">
                        {m.targetDir}
                      </div>
                    </div>

                    <div className="flex items-center gap-2 shrink-0">
                      <button
                        type="button"
                        onClick={() => onOpenFolder(m.targetDir)}
                        title={t.savesOpenFolder}
                        aria-label={t.savesOpenFolder}
                        className="h-8 w-8 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.08] text-[#a1a1a6] hover:text-[#ededed] flex items-center justify-center transition-colors cursor-pointer"
                      >
                        <FolderOpen className="w-3.5 h-3.5" strokeWidth={1.5} />
                      </button>
                      <button
                        type="button"
                        disabled={busySaveKey !== null}
                        onClick={() => onRestoreSave(m.saveKey)}
                        className="h-8 px-3 rounded-lg hover:bg-[#e5484d]/10 disabled:opacity-45 border border-[#e5484d]/30 text-[12px] font-medium text-[#f29ca0] transition-colors cursor-pointer"
                      >
                        {busySaveKey === m.saveKey
                          ? t.savesRestoring
                          : t.savesRestoreAction}
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </section>
          )}
        </div>

        {/* Footer */}
        <footer className="pt-4 border-t border-white/[0.08] flex items-center justify-between gap-4 flex-wrap text-[13px] text-[#7e7e85]">
          <p className="leading-[1.65]">{t.savesFooterNotice}</p>
          {catalog?.updatedAt && (
            <bdi dir="ltr" className="font-mono-data text-[12px] text-[#7e7e85]">
              {catalog.updatedAt}
            </bdi>
          )}
        </footer>
      </div>
    </div>
  );
}
