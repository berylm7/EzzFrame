import { useEffect, useMemo, useState } from "react";
import { ArrowLeft, RefreshCw, Search } from "lucide-react";
import { api } from "../api";
import type { Dictionary, Lang } from "../i18n";
import {
  isHybridWarning,
  resolveSteamCoverUrl,
  type DownloadProgressEvent,
  type GameEntry,
  type ResolvedSavePath,
  type SaveFileCatalog,
  type SaveFileEntry,
  type SaveFileManifest,
} from "../types";
import { DownloadProgressBar } from "./DownloadProgressBar";

interface SaveFilesViewProps {
  t: Dictionary;
  lang: Lang;
  catalog: SaveFileCatalog | null;
  loading: boolean;
  games: GameEntry[];
  installedManifests: SaveFileManifest[];
  busySaveKey: string | null;
  downloadProgress?: DownloadProgressEvent | null;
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
  return resolveSteamCoverUrl(steamAppId, coverUrl);
}

export function SaveFilesView({
  t,
  lang,
  catalog,
  loading,
  games,
  installedManifests,
  busySaveKey,
  downloadProgress = null,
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
  const [selectedDirsByGroup, setSelectedDirsByGroup] = useState<
    Record<string, string>
  >({});

  useEffect(() => {
    if (resetSignal > 0) {
      setActiveGroupKey(null);
      setChapterQuery("");
    }
  }, [resetSignal]);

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
  // LEVEL 2: Selected Game — Asymmetric Save Manager Workspace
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

    const candidateDirs = Array.from(
      new Set(
        activeGroup.entries
          .flatMap((e) => resolvedPaths[e.id]?.candidateDirs ?? [])
          .filter(Boolean)
      )
    );
    const userSelectedDir = selectedDirsByGroup[activeGroup.groupKey] ?? null;

    const resolvedDirKey = normalizeDirPath(
      userSelectedDir ?? firstResolved?.resolvedDir
    );
    const activeInstalledManifest =
      activeGroup.entries
        .map((e) => manifestMap.get(e.id))
        .find((m): m is SaveFileManifest => Boolean(m)) ??
      (resolvedDirKey
        ? installedManifests.find(
            (m) => normalizeDirPath(m.targetDir) === resolvedDirKey
          ) ?? null
        : null);

    const firstInstalledDir = activeInstalledManifest?.targetDir ?? null;
    const primaryFolder =
      userSelectedDir ??
      firstInstalledDir ??
      (firstResolved?.exists ? firstResolved.resolvedDir : null);
    const effectiveTargetDir =
      userSelectedDir ??
      firstInstalledDir ??
      firstResolved?.resolvedDir ??
      null;

    const handlePickCustomFolder = async () => {
      try {
        const picked = await api.pickFolder(t.savesLocalSelectTarget);
        if (picked) {
          setSelectedDirsByGroup((prev) => ({
            ...prev,
            [activeGroup.groupKey]: picked,
          }));
        }
      } catch {
        // User cancelled or dialog unavailable
      }
    };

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
        <div
          dir={lang === "en" ? "ltr" : "rtl"}
          className="min-h-full flex flex-col"
        >
          {/* Game Hero Banner — the single visual moment on the screen */}
          <div className="relative h-44 w-full bg-[#0f0f10] overflow-hidden border-b border-white/[0.08] shrink-0">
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
                className="w-full h-full object-cover object-center opacity-45"
              />
            )}
            <div className="absolute inset-0 bg-gradient-to-t from-[#141415] via-[#141415]/60 to-[#0f0f10]/40" />

            <div className="absolute inset-0 max-w-[1080px] mx-auto px-8 py-5 flex flex-col justify-between">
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
                    className="w-4 h-4 icon-directional text-[#a1a1a6]"
                    strokeWidth={1.5}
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
                    className={`w-4 h-4 ${loading ? "animate-spin" : ""}`}
                    strokeWidth={1.5}
                  />
                </button>
              </div>

              <div className="space-y-1">
                <h1 className="text-[26px] font-semibold leading-[1.25] text-[#ededed]">
                  <bdi>{activeGroup.name}</bdi>
                </h1>
                <div className="flex items-center gap-2.5 text-[13px] text-[#a1a1a6] flex-wrap">
                  <span>{formatSaveCount(activeGroup.entries.length)}</span>

                  {activeInstalledManifest && (
                    <>
                      <span className="text-white/20">·</span>
                      <span className="text-[#4cc38a] font-medium">
                        {t.savesInstalledBadge}
                      </span>
                    </>
                  )}

                  {firstResolved?.exists ? (
                    <>
                      <span className="text-white/20">·</span>
                      <span>{t.savesPathDetectedBadge}</span>
                    </>
                  ) : matchedGame ? (
                    <>
                      <span className="text-white/20">·</span>
                      <span>{t.arabicDetectedOnPc}</span>
                    </>
                  ) : null}
                </div>
              </div>
            </div>
          </div>

          {/* Asymmetric 2-Column Workspace */}
          <div className="flex-1 w-full max-w-[1080px] mx-auto px-8 py-7 space-y-6">
            {matchedGame && isHybridWarning(matchedGame.anticheat) && (
              <div className="px-4 py-3.5 rounded-xl bg-[#1a1a1c] border border-[#e0a346]/30 space-y-1.5">
                <div className="flex items-baseline justify-between gap-3 flex-wrap">
                  <span className="text-[14px] font-medium text-[#e0a346]">
                    {t.hybridWarningTitle}
                  </span>
                  {(matchedGame.anticheat?.names?.length ?? 0) > 0 && (
                    <bdi
                      dir="ltr"
                      className="font-mono-data text-[12px] text-[#a1a1a6]"
                    >
                      {matchedGame.anticheat?.names.join(" / ")}
                    </bdi>
                  )}
                </div>
                <p className="text-[13px] text-[#ededed]/85 leading-[1.7]">
                  {t.hybridWarningBody}
                </p>
              </div>
            )}

            <div className="grid grid-cols-1 lg:grid-cols-[1fr_280px] gap-8 items-start">
              {/* Main Column: Flat Hairline List of Saves */}
              <div className="min-w-0 space-y-4">
                <div className="flex items-center justify-between gap-4 flex-wrap">
                  <h2 className="text-[15px] font-medium text-[#ededed]">
                    {t.savesAvailableTitle}
                  </h2>

                  {activeGroup.entries.length > 5 && (
                    <div className="relative w-56">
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

                {visibleEntries.length === 0 ? (
                  <div className="py-12 border-t border-white/[0.08] text-[14px] text-[#a1a1a6]">
                    {t.savesEmptyTitle}
                  </div>
                ) : (
                  <div className="divide-y divide-white/[0.08] border-y border-white/[0.08]">
                    {visibleEntries.map((entry) => {
                      const installed = manifestMap.get(entry.id);
                      const resolved = resolvedPaths[entry.id];
                      const isBusy = busySaveKey === entry.id;
                      const metaParts: string[] = [
                        ...entry.tags,
                        ...(entry.author ? [entry.author] : []),
                      ];

                      return (
                        <div
                          key={entry.id}
                          className="py-4 flex items-center justify-between gap-4 flex-wrap sm:flex-nowrap"
                        >
                          <div className="min-w-0 flex-1 space-y-1">
                            <div className="flex items-baseline gap-2.5 flex-wrap">
                              <h3 className="text-[15px] font-medium text-[#ededed] leading-[1.4]">
                                <bdi>{entry.title || entry.name}</bdi>
                              </h3>
                              {entry.version && (
                                <bdi
                                  dir="ltr"
                                  className="font-mono-data text-[12px] text-[#7e7e85]"
                                >
                                  v{entry.version}
                                </bdi>
                              )}
                              {entry.requiredVersion && (
                                <span className="text-[11px] text-[#a1a1a6] bg-white/[0.05] border border-white/[0.08] px-1.5 py-0.5 rounded">
                                  {t.savesRequiresVersionPrefix}{" "}
                                  <bdi dir="ltr" className="font-mono-data">
                                    {entry.requiredVersion}
                                  </bdi>
                                </span>
                              )}
                              {installed && (
                                <span className="text-[12px] font-medium text-[#4cc38a]">
                                  {t.savesInstalledBadge}
                                </span>
                              )}
                            </div>

                            {entry.notes && (
                              <p className="text-[13px] text-[#a1a1a6] leading-[1.65] max-w-[65ch]">
                                {entry.notes}
                              </p>
                            )}

                            {(metaParts.length > 0 || entry.sourceUrl) && (
                              <div className="flex items-center gap-2 flex-wrap text-[12px] text-[#7e7e85] pt-0.5">
                                {metaParts.map((part, i) => (
                                  <span
                                    key={`${part}-${i}`}
                                    className="inline-flex items-center gap-2"
                                  >
                                    {i > 0 && (
                                      <span className="text-white/15">·</span>
                                    )}
                                    <bdi>{part}</bdi>
                                  </span>
                                ))}

                                {entry.sourceUrl && (
                                  <>
                                    {metaParts.length > 0 && (
                                      <span className="text-white/15">·</span>
                                    )}
                                    <button
                                      type="button"
                                      onClick={() =>
                                        onOpenExternal(entry.sourceUrl!)
                                      }
                                      className="text-[#a1a1a6] hover:text-[#ededed] underline underline-offset-4 decoration-white/20 hover:decoration-white/50 transition-colors cursor-pointer"
                                    >
                                      {t.savesSourceLink}
                                    </button>
                                  </>
                                )}
                              </div>
                            )}
                          </div>

                          {/* Quiet Row Action */}
                          <div className="shrink-0 space-y-2 min-w-[130px] flex flex-col items-end">
                            {installed ? (
                              <button
                                type="button"
                                disabled={busySaveKey !== null}
                                onClick={() => onRestoreSave(entry.id)}
                                className="h-8 px-3.5 rounded-lg bg-transparent hover:bg-[#e5484d]/10 border border-[#e5484d]/35 text-[13px] font-medium text-[#f29ca0] transition-colors cursor-pointer disabled:opacity-45"
                              >
                                {isBusy ? t.savesRestoring : t.savesRestoreAction}
                              </button>
                            ) : (
                              <button
                                type="button"
                                disabled={busySaveKey !== null}
                                onClick={() =>
                                  onInstallEntry(
                                    entry,
                                    userSelectedDir ??
                                      resolved?.resolvedDir ??
                                      null,
                                    matchedGame?.id ?? null
                                  )
                                }
                                className="h-8 px-3.5 rounded-lg bg-[#222225] hover:bg-[#ededed] hover:text-[#141415] border border-white/[0.1] text-[13px] font-medium text-[#ededed] transition-colors cursor-pointer disabled:opacity-45"
                              >
                                {isBusy
                                  ? t.savesInstalling
                                  : (userSelectedDir ?? resolved?.resolvedDir)
                                    ? t.savesInstallAction
                                    : t.savesPickFolderAndInstall}
                              </button>
                            )}
                            {isBusy && !installed && downloadProgress && (
                              <div className="w-52">
                                <DownloadProgressBar
                                  t={t}
                                  progress={downloadProgress}
                                  compact
                                />
                              </div>
                            )}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>

              {/* Asymmetric Side Utility Rail — Backup, Export, Local Install, Folder Info */}
              <aside className="rounded-xl bg-[#1a1a1c] border border-white/[0.08] p-5 space-y-5 lg:sticky lg:top-6">
                {activeInstalledManifest && (
                  <div className="pb-5 border-b border-white/[0.08] space-y-3">
                    <div className="space-y-1">
                      <div className="text-[14px] font-medium text-[#4cc38a]">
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
                      {activeInstalledManifest.reboundSteamId && (
                        <div className="text-[12px] text-[#4cc38a]/90 pt-0.5 leading-[1.5]">
                          {t.savesReboundBadge}{" "}
                          <bdi dir="ltr" className="font-mono-data text-[#a1a1a6]">
                            ({activeInstalledManifest.reboundSteamId})
                          </bdi>
                        </div>
                      )}
                    </div>
                    <button
                      type="button"
                      disabled={busySaveKey !== null}
                      onClick={() =>
                        onRestoreSave(activeInstalledManifest.saveKey)
                      }
                      className="w-full h-9 rounded-lg bg-[#e5484d]/12 hover:bg-[#e5484d]/20 border border-[#e5484d]/35 text-[13px] font-medium text-[#f29ca0] transition-colors cursor-pointer disabled:opacity-45"
                    >
                      {busySaveKey === activeInstalledManifest.saveKey
                        ? t.savesRestoring
                        : t.savesRestoreAction}
                    </button>
                  </div>
                )}

                <div className="space-y-2.5">
                  <button
                    type="button"
                    disabled={busySaveKey !== null}
                    onClick={() =>
                      onExportGameSave(activeGroup.name, primaryFolder)
                    }
                    className="w-full h-10 rounded-lg bg-[#ededed] hover:bg-white text-[#141415] text-[14px] font-medium transition-colors cursor-pointer disabled:opacity-45"
                  >
                    {busySaveKey === "export"
                      ? t.savesExporting
                      : t.savesExportMySave}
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
                    className="w-full h-9 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.08] text-[13px] font-medium text-[#ededed] transition-colors cursor-pointer disabled:opacity-45"
                  >
                    {t.savesInstallFromPc}
                  </button>

                  {primaryFolder && (
                    <button
                      type="button"
                      onClick={() => onOpenFolder(primaryFolder)}
                      className="w-full h-9 rounded-lg bg-transparent hover:bg-white/[0.04] border border-white/[0.08] text-[13px] text-[#a1a1a6] hover:text-[#ededed] transition-colors cursor-pointer"
                    >
                      {t.savesOpenFolder}
                    </button>
                  )}
                </div>

                {/* Quiet Metadata & Notes */}
                <div className="pt-4 border-t border-white/[0.08] space-y-3 text-[13px]">
                  {candidateDirs.length > 1 && (
                    <div className="space-y-1.5">
                      <label className="block text-[12px] text-[#d8aa5b] leading-[1.5]">
                        {t.savesSelectAccountFolder}
                      </label>
                      <select
                        dir="ltr"
                        value={effectiveTargetDir ?? ""}
                        onChange={(e) =>
                          setSelectedDirsByGroup((prev) => ({
                            ...prev,
                            [activeGroup.groupKey]: e.target.value,
                          }))
                        }
                        className="w-full h-8 px-2 rounded-lg bg-[#141415] border border-white/[0.12] font-mono-data text-[11px] text-[#ededed] focus:border-white/30 transition-colors"
                      >
                        {candidateDirs.map((dir) => {
                          const label =
                            dir.split(/[\\/]/).filter(Boolean).pop() ?? dir;
                          return (
                            <option key={dir} value={dir}>
                              {label}
                            </option>
                          );
                        })}
                        {userSelectedDir &&
                          !candidateDirs.includes(userSelectedDir) && (
                            <option value={userSelectedDir}>
                              {userSelectedDir
                                .split(/[\\/]/)
                                .filter(Boolean)
                                .pop() ?? userSelectedDir}
                            </option>
                          )}
                      </select>
                    </div>
                  )}

                  {effectiveTargetDir && (
                    <div className="space-y-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-[12px] text-[#7e7e85]">
                          {t.savesDetectedPathLabel}
                        </span>
                        <button
                          type="button"
                          onClick={() => void handlePickCustomFolder()}
                          className="text-[11px] text-[#a1a1a6] hover:text-[#ededed] underline underline-offset-4 decoration-white/20 hover:decoration-white/50 transition-colors cursor-pointer"
                        >
                          {t.savesChangeFolder}
                        </button>
                      </div>
                      <div
                        dir="ltr"
                        className="font-mono-data text-[12px] text-[#a1a1a6] break-all leading-[1.55]"
                      >
                        {effectiveTargetDir}
                      </div>
                    </div>
                  )}

                  {!activeInstalledManifest && (
                    <p className="text-[12px] text-[#7e7e85] leading-[1.65]">
                      {t.savesAutoBackupHint}
                    </p>
                  )}

                  {hasSteamCloudWarning && (
                    <p className="text-[12px] text-[#d8aa5b] leading-[1.65]">
                      {t.savesSteamCloudNote}
                    </p>
                  )}
                </div>
              </aside>
            </div>
          </div>

          {/* Footer */}
          <footer className="max-w-[1080px] w-full mx-auto px-8 pb-7 pt-4 border-t border-white/[0.08] flex items-center justify-between gap-4 flex-wrap text-[13px] text-[#7e7e85]">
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
  // LEVEL 1: Main Games Grid — One Card per Game
  // =========================================================================
  return (
    <div dir="ltr" className="flex-1 overflow-y-auto">
      <div
        dir={lang === "en" ? "ltr" : "rtl"}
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
              className="h-9 px-3 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.08] text-[13px] font-medium text-[#ededed] transition-colors cursor-pointer disabled:opacity-45"
            >
              {t.savesExportLocal}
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
              className="h-9 px-3 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.08] text-[13px] font-medium text-[#ededed] inline-flex items-center gap-2 transition-colors cursor-pointer disabled:opacity-45"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 text-[#a1a1a6] ${loading ? "animate-spin" : ""}`}
                strokeWidth={1.6}
              />
              <span>{t.savesRefresh}</span>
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
                    .map((e) =>
                      normalizeDirPath(resolvedPaths[e.id]?.resolvedDir)
                    )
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
                        .join(" · ");

                return (
                  <button
                    key={group.groupKey}
                    type="button"
                    onClick={() => {
                      setActiveGroupKey(group.groupKey);
                      setChapterQuery("");
                    }}
                    className="group text-start rounded-xl overflow-hidden bg-[#1a1a1c] border border-white/[0.08] hover:border-white/[0.22] transition-colors flex flex-col cursor-pointer"
                  >
                    {/* Game Cover — clean artwork without floating badge clutter */}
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
                          className="w-full h-full object-cover"
                        />
                      ) : (
                        <div className="w-full h-full p-4 flex items-end bg-[#18181b]">
                          <span className="text-[18px] font-medium text-[#ededed]/85 line-clamp-2">
                            <bdi>{group.name}</bdi>
                          </span>
                        </div>
                      )}
                      <div className="absolute inset-x-0 bottom-0 h-14 bg-gradient-to-t from-[#1a1a1c] to-transparent pointer-events-none" />

                      {hasInstalled && (
                        <span className="absolute top-3 end-3 px-2 py-0.5 rounded-md bg-[#141415]/90 border border-[#4cc38a]/40 text-[12px] font-medium text-[#7ee0b0]">
                          {t.savesInstalledBadge}
                        </span>
                      )}
                    </div>

                    {/* Quiet Card Body */}
                    <div className="p-4 flex-1 w-full flex flex-col justify-between gap-2.5">
                      <div className="space-y-1">
                        <div className="flex items-baseline justify-between gap-3">
                          <h3 className="text-[16px] font-medium leading-[1.35] text-[#ededed] truncate">
                            <bdi>{group.name}</bdi>
                          </h3>
                          <span className="text-[12px] text-[#7e7e85] shrink-0">
                            {formatSaveCount(group.entries.length)}
                          </span>
                        </div>
                        {previewLine && (
                          <p className="text-[13px] text-[#a1a1a6] leading-[1.55] line-clamp-2">
                            <bdi>{previewLine}</bdi>
                          </p>
                        )}
                      </div>

                      {(hasDetectedPath || matchedGame) && !hasInstalled && (
                        <div className="flex items-center gap-1.5 text-[12px] text-[#7e7e85]">
                          <span className="w-1.5 h-1.5 rounded-full bg-[#76b900]" />
                          <span>
                            {hasDetectedPath
                              ? t.savesPathDetectedBadge
                              : t.arabicDetectedOnPc}
                          </span>
                        </div>
                      )}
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
                    className="py-3.5 flex items-center justify-between gap-4"
                  >
                    <div className="min-w-0 space-y-0.5">
                      <div className="flex items-center gap-2 flex-wrap">
                        <span className="text-[14px] font-medium text-[#ededed] truncate">
                          <bdi>{m.gameName}</bdi>
                        </span>
                        {m.saveTitle && (
                          <span className="text-[13px] text-[#a1a1a6] truncate">
                            · <bdi>{m.saveTitle}</bdi>
                          </span>
                        )}
                        {m.backupZipPath && (
                          <span className="text-[12px] text-[#4cc38a]">
                            · {t.savesBackupNote}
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
                        className="h-8 px-3 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.08] text-[12px] text-[#a1a1a6] hover:text-[#ededed] transition-colors cursor-pointer"
                      >
                        {t.savesOpenFolder}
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
