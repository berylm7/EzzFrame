import { useEffect, useMemo, useState } from "react";
import {
  ArrowLeft,
  CheckCircle2,
  ExternalLink,
  FolderPlus,
  Lock,
  Play,
  RefreshCw,
  Search,
} from "lucide-react";
import { GameModsTab } from "./GameModsTab";
import type { Dictionary, Lang } from "../i18n";
import {
  isHybridWarning,
  isOnlineBlocked,
  resolveSteamCoverUrl,
  type DownloadProgressEvent,
  type GameAnalysis,
  type GameArtwork,
  type GameEntry,
  type GameModStatus,
  type ModArchiveInspection,
  type ModCatalogGame,
} from "../types";

interface ModsSectionViewProps {
  t: Dictionary;
  lang: Lang;
  games: GameEntry[];
  modCatalog: ModCatalogGame[];
  artworks: Record<string, GameArtwork>;
  analyses: Record<string, GameAnalysis>;
  modStatuses: Record<string, GameModStatus>;
  selectedGameId: string | null;
  pendingInspection?: { gameId: string; inspection: ModArchiveInspection } | null;
  resetSignal?: number;
  scanning: boolean;
  busyOp: string | null;
  downloadProgress?: DownloadProgressEvent | null;
  onSelectGame: (gameId: string | null) => void;
  onScanGames: () => void;
  onAddFolder: () => void;
  onOpenNexus: (url: string) => void;
  onOpenDiscord: () => void;
  onPickAndInstallMod: (gameId: string) => void;
  onInstallPrerequisite: (gameId: string, prerequisiteId: string) => void;
  onLaunchTool: (toolPath: string) => void;
  onConfirmPendingInstall: (gameId: string, filePath: string) => void;
  onDismissPendingInspection: () => void;
  onUninstallMod: (gameId: string, modId: string) => void;
  onOpenFolder: (path: string) => void;
  onLaunchGame: (game: GameEntry) => void;
}

function normalizeName(s: string): string {
  return s.toLowerCase().replace(/[^a-z0-9]/g, "");
}

function getSteamHeaderUrl(
  steamAppId?: string | null,
  explicitCoverUrl?: string | null
): string | null {
  return resolveSteamCoverUrl(steamAppId, explicitCoverUrl);
}

export function ModsSectionView({
  t,
  lang,
  games,
  modCatalog,
  artworks,
  analyses,
  modStatuses,
  selectedGameId,
  pendingInspection = null,
  resetSignal = 0,
  scanning,
  busyOp,
  downloadProgress = null,
  onSelectGame,
  onScanGames,
  onAddFolder,
  onOpenNexus,
  onOpenDiscord,
  onPickAndInstallMod,
  onInstallPrerequisite,
  onLaunchTool,
  onConfirmPendingInstall,
  onDismissPendingInspection,
  onUninstallMod,
  onOpenFolder,
  onLaunchGame,
}: ModsSectionViewProps) {
  const [query, setQuery] = useState("");
  const [filterMode, setFilterMode] = useState<"all" | "installed">("all");
  const [selectedCatalogProfileId, setSelectedCatalogProfileId] = useState<
    string | null
  >(null);
  const [failedCovers, setFailedCovers] = useState<Record<string, boolean>>({});

  useEffect(() => {
    if (resetSignal > 0) {
      setSelectedCatalogProfileId(null);
    }
  }, [resetSignal]);

  useEffect(() => {
    if (selectedGameId) {
      setSelectedCatalogProfileId(null);
    }
  }, [selectedGameId]);

  useEffect(() => {
    if (!selectedGameId && !selectedCatalogProfileId) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (selectedGameId) onSelectGame(null);
        if (selectedCatalogProfileId) setSelectedCatalogProfileId(null);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [selectedGameId, selectedCatalogProfileId, onSelectGame]);

  const offlineModdableCatalogMatches = useMemo(() => {
    const allowedGameIds = new Set<string>();
    for (const entry of modCatalog) {
      if (!entry.allowsOfflineMods) continue;
      for (const g of games) {
        if (
          modStatuses[g.id]?.profileId === entry.profileId ||
          (entry.steamAppId && g.steamAppId?.trim() === entry.steamAppId.trim()) ||
          normalizeName(g.name) === normalizeName(entry.name)
        ) {
          allowedGameIds.add(g.id);
        }
      }
    }
    return allowedGameIds;
  }, [games, modCatalog, modStatuses]);

  const isBlocked = (g: GameEntry) => {
    if (modStatuses[g.id]?.allowsOfflineMods || offlineModdableCatalogMatches.has(g.id)) {
      return false;
    }
    return isOnlineBlocked(analyses[g.id]?.anticheat) || isOnlineBlocked(g.anticheat);
  };

  const isHybrid = (g: GameEntry) =>
    !isBlocked(g) &&
    (isHybridWarning(analyses[g.id]?.anticheat) || isHybridWarning(g.anticheat));

  // Match curated catalog entries to locally installed games
  const {
    installedMatchesByProfile,
    supportedInstalledGameIds,
    catalogOnlyGames,
  } = useMemo(() => {
    const byProfile = new Map<string, GameEntry>();
    const supportedIds = new Set<string>();
    const unowned: ModCatalogGame[] = [];

    for (const entry of modCatalog) {
      const matched =
        games.find((g) => modStatuses[g.id]?.profileId === entry.profileId) ??
        (entry.steamAppId
          ? games.find((g) => g.steamAppId?.trim() === entry.steamAppId?.trim())
          : undefined) ??
        games.find((g) => normalizeName(g.name) === normalizeName(entry.name));

      if (matched) {
        byProfile.set(entry.profileId, matched);
        supportedIds.add(matched.id);
      } else {
        unowned.push(entry);
      }
    }

    for (const g of games) {
      if (modStatuses[g.id]?.nexusDirectMatch) {
        supportedIds.add(g.id);
      }
    }

    return {
      installedMatchesByProfile: byProfile,
      supportedInstalledGameIds: supportedIds,
      catalogOnlyGames: unowned,
    };
  }, [games, modCatalog, modStatuses]);

  const isCatalogSupported = (g: GameEntry) =>
    supportedInstalledGameIds.has(g.id) ||
    Boolean(modStatuses[g.id]?.nexusDirectMatch);

  const selectedGame = selectedGameId
    ? games.find((g) => g.id === selectedGameId) ?? null
    : null;

  const selectedCatalogGame = useMemo(() => {
    if (!selectedCatalogProfileId || selectedGame) return null;
    const found =
      modCatalog.find((c) => c.profileId === selectedCatalogProfileId) ?? null;
    if (!found) return null;
    // If this game was just added/detected on PC, promote seamlessly to the live view
    const liveMatch = installedMatchesByProfile.get(found.profileId);
    if (liveMatch) return null;
    return found;
  }, [
    selectedCatalogProfileId,
    selectedGame,
    modCatalog,
    installedMatchesByProfile,
  ]);

  const q = query.trim().toLowerCase();

  const sortedInstalled = useMemo(() => {
    return [...games]
      .filter((g) => {
        if (!q) return true;
        const engine = modStatuses[g.id]?.engineLabel?.toLowerCase() ?? "";
        return g.name.toLowerCase().includes(q) || engine.includes(q);
      })
      .sort((a, b) => {
        const rank = (g: GameEntry) =>
          isBlocked(g) ? 2 : isCatalogSupported(g) ? 0 : 1;
        const ra = rank(a);
        const rb = rank(b);
        if (ra !== rb) return ra - rb;
        const am = modStatuses[a.id]?.installedMods.length ?? 0;
        const bm = modStatuses[b.id]?.installedMods.length ?? 0;
        if (am > 0 !== bm > 0) return bm - am;
        return a.name.localeCompare(b.name);
      });
  }, [games, q, modStatuses, analyses, supportedInstalledGameIds]);

  const filteredCatalogOnly = useMemo(() => {
    if (filterMode === "installed") return [];
    return catalogOnlyGames.filter((entry) => {
      if (!q) return true;
      return (
        entry.name.toLowerCase().includes(q) ||
        entry.engineLabel.toLowerCase().includes(q)
      );
    });
  }, [catalogOnlyGames, filterMode, q]);

  // Installed Game Detail View
  if (selectedGame) {
    const blocked = isBlocked(selectedGame);
    const hybrid = isHybrid(selectedGame);
    const unsupported = !blocked && !isCatalogSupported(selectedGame);
    const blockedNames =
      analyses[selectedGame.id]?.anticheat?.names?.length
        ? analyses[selectedGame.id].anticheat.names
        : selectedGame.anticheat?.names ?? [];
    const artwork = artworks[selectedGame.id];
    const status = modStatuses[selectedGame.id] ?? null;
    const heroSrc =
      artwork?.heroDataUri ??
      artwork?.coverDataUri ??
      (!failedCovers[`inst:${selectedGame.id}`]
        ? getSteamHeaderUrl(selectedGame.steamAppId, status?.coverUrl)
        : null);

    return (
      <div dir="ltr" className="flex-1 overflow-y-auto">
        <div dir={lang === "en" ? "ltr" : "rtl"}>
          <div className="relative h-48 w-full bg-[#0f0f10] overflow-hidden border-b border-white/[0.08]">
            {heroSrc && (
              <img
                src={heroSrc}
                alt=""
                onError={() =>
                  setFailedCovers((prev) => ({
                    ...prev,
                    [`inst:${selectedGame.id}`]: true,
                  }))
                }
                className={`w-full h-full object-cover object-center ${
                  blocked || unsupported
                    ? "grayscale-[65%] opacity-35"
                    : "opacity-45"
                }`}
              />
            )}
            <div className="absolute inset-0 bg-gradient-to-t from-[#141415] via-[#141415]/60 to-[#0f0f10]/40" />

            <div className="absolute inset-0 max-w-[1040px] mx-auto px-8 py-6 flex flex-col justify-between">
              <div>
                <button
                  type="button"
                  onClick={() => onSelectGame(null)}
                  className="inline-flex items-center gap-2 h-8 px-3 rounded-lg bg-[#141415]/75 hover:bg-[#141415] border border-white/[0.12] text-[13px] font-medium text-[#ededed] transition-colors cursor-pointer"
                >
                  <ArrowLeft
                    className="w-4 h-4 icon-directional"
                    strokeWidth={1.6}
                  />
                  <span>{t.modsBackToGames}</span>
                </button>
              </div>

              <div className="flex items-end justify-between gap-4 flex-wrap">
                <div className="space-y-1">
                  <h1 className="text-[26px] font-semibold leading-[1.25] text-[#ededed]">
                    <bdi>{selectedGame.name}</bdi>
                  </h1>
                  <div className="flex items-center gap-2.5 text-[14px] text-[#a1a1a6]">
                    <span>
                      {t.sourceLabels[selectedGame.source] ??
                        selectedGame.source}
                    </span>
                    {status && (
                      <>
                        <span className="text-white/20">•</span>
                        <bdi dir="ltr" className="font-mono-data text-[13px]">
                          {status.engineLabel}
                        </bdi>
                      </>
                    )}
                  </div>
                </div>

                {!blocked &&
                  !unsupported &&
                  (status?.installedMods.length ?? 0) > 0 && (
                  <button
                    type="button"
                    disabled={busyOp !== null}
                    onClick={() => onLaunchGame(selectedGame)}
                    className="h-9 px-4 rounded-lg bg-[#ededed] hover:bg-white disabled:opacity-45 text-[#141415] text-[14px] font-medium flex items-center gap-2 transition-colors cursor-pointer"
                  >
                    <Play className="w-3.5 h-3.5" strokeWidth={2} />
                    <span>{t.launchGame}</span>
                  </button>
                )}
              </div>
            </div>
          </div>

          <div className="max-w-[1040px] mx-auto px-8 py-7">
            {blocked ? (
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
            ) : unsupported ? (
              <section className="max-w-xl space-y-4">
                <div className="inline-flex items-center gap-2 px-2.5 py-1 rounded-md bg-white/[0.05] border border-white/[0.1] text-[12px] font-medium text-[#a1a1a6]">
                  <Lock className="w-3.5 h-3.5 shrink-0" strokeWidth={1.75} />
                  <span>{t.modsUnsupportedBadge}</span>
                </div>
                <h2 className="text-[20px] font-medium text-[#ededed]">
                  {t.modsUnsupportedTitle}
                </h2>
                <p className="text-[15px] text-[#a1a1a6] leading-[1.75]">
                  {t.modsUnsupportedBody}
                </p>
                <p className="text-[13px] text-[#7e7e85] pt-2 border-t border-white/[0.08] leading-[1.7]">
                  {t.modsUnsupportedHint}
                </p>
                <div className="pt-1">
                  <button
                    type="button"
                    onClick={onOpenDiscord}
                    className="h-9 px-4 rounded-lg bg-[#5865F2]/15 hover:bg-[#5865F2]/25 border border-[#5865F2]/40 text-[#c9cdfb] hover:text-white text-[13px] font-medium transition-colors cursor-pointer"
                  >
                    {t.modsUnsupportedDiscordAction}
                  </button>
                </div>
              </section>
            ) : (
              <div className="space-y-6">
                {hybrid &&
                  !(lang === "ar"
                    ? status?.onlineWarningAr
                    : status?.onlineWarningEn) && (
                    <div className="px-4 py-3.5 rounded-xl bg-[#1a1a1c] border border-[#e0a346]/30 space-y-1.5">
                      <div className="flex items-baseline justify-between gap-3 flex-wrap">
                        <span className="text-[14px] font-medium text-[#e0a346]">
                          {t.hybridWarningTitle}
                        </span>
                        {blockedNames.length > 0 && (
                          <bdi
                            dir="ltr"
                            className="font-mono-data text-[12px] text-[#a1a1a6]"
                          >
                            {blockedNames.join(" / ")}
                          </bdi>
                        )}
                      </div>
                      <p className="text-[13px] text-[#ededed]/85 leading-[1.7]">
                        {t.hybridWarningBody}
                      </p>
                    </div>
                  )}

                <GameModsTab
                  t={t}
                  lang={lang}
                  status={status}
                  busyOp={busyOp}
                  downloadProgress={downloadProgress}
                  pendingInspection={
                    pendingInspection?.gameId === selectedGame.id
                      ? pendingInspection.inspection
                      : null
                  }
                  onOpenNexus={onOpenNexus}
                  onPickAndInstallMod={() => onPickAndInstallMod(selectedGame.id)}
                  onInstallPrerequisite={(pid) =>
                    onInstallPrerequisite(selectedGame.id, pid)
                  }
                  onLaunchTool={onLaunchTool}
                  onConfirmPendingInstall={(fp) =>
                    onConfirmPendingInstall(selectedGame.id, fp)
                  }
                  onDismissPendingInspection={onDismissPendingInspection}
                  onUninstallMod={(modId) =>
                    onUninstallMod(selectedGame.id, modId)
                  }
                  onOpenFolder={() => onOpenFolder(selectedGame.rootDir)}
                />
              </div>
            )}
          </div>
        </div>
      </div>
    );
  }

  // Supported Catalog Game Detail View (not yet detected on this PC)
  if (selectedCatalogGame) {
    const coverKey = `cat:${selectedCatalogGame.profileId}`;
    const heroSrc = failedCovers[coverKey]
      ? null
      : getSteamHeaderUrl(
          selectedCatalogGame.steamAppId,
          selectedCatalogGame.coverUrl
        );
    const guideNote =
      lang === "ar"
        ? selectedCatalogGame.guideNoteAr
        : selectedCatalogGame.guideNoteEn;
    const onlineWarning =
      lang === "ar"
        ? selectedCatalogGame.onlineWarningAr
        : selectedCatalogGame.onlineWarningEn;

    return (
      <div dir="ltr" className="flex-1 overflow-y-auto">
        <div dir={lang === "en" ? "ltr" : "rtl"}>
          <div className="relative h-48 w-full bg-[#0f0f10] overflow-hidden border-b border-white/[0.08]">
            {heroSrc && (
              <img
                src={heroSrc}
                alt=""
                onError={() =>
                  setFailedCovers((prev) => ({ ...prev, [coverKey]: true }))
                }
                className="w-full h-full object-cover object-center opacity-45"
              />
            )}
            <div className="absolute inset-0 bg-gradient-to-t from-[#141415] via-[#141415]/60 to-[#0f0f10]/40" />

            <div className="absolute inset-0 max-w-[1040px] mx-auto px-8 py-6 flex flex-col justify-between">
              <div>
                <button
                  type="button"
                  onClick={() => setSelectedCatalogProfileId(null)}
                  className="inline-flex items-center gap-2 h-8 px-3 rounded-lg bg-[#141415]/75 hover:bg-[#141415] border border-white/[0.12] text-[13px] font-medium text-[#ededed] transition-colors cursor-pointer"
                >
                  <ArrowLeft
                    className="w-4 h-4 icon-directional"
                    strokeWidth={1.6}
                  />
                  <span>{t.modsBackToGames}</span>
                </button>
              </div>

              <div className="space-y-1">
                <h1 className="text-[26px] font-semibold leading-[1.25] text-[#ededed]">
                  <bdi>{selectedCatalogGame.name}</bdi>
                </h1>
                <div className="flex items-center gap-2.5 text-[14px] text-[#a1a1a6]">
                  <bdi dir="ltr" className="font-mono-data text-[13px]">
                    {selectedCatalogGame.engineLabel}
                  </bdi>
                  <span className="text-white/20">•</span>
                  <bdi dir="ltr" className="font-mono-data text-[13px]">
                    {selectedCatalogGame.installDestinationHint}
                  </bdi>
                </div>
              </div>
            </div>
          </div>

          <div className="max-w-[1040px] mx-auto px-8 py-7">
            <div className="grid grid-cols-1 lg:grid-cols-[1fr_290px] gap-8 items-start">
              <div className="space-y-8 min-w-0">
                {/* Not installed on PC notice */}
                <div className="p-4 rounded-xl bg-[#1a1a1c] border border-white/[0.1] space-y-1.5">
                  <div className="text-[14px] font-medium text-[#ededed]">
                    {t.modsNotInstalledBannerTitle}
                  </div>
                  <p className="text-[13px] text-[#a1a1a6] leading-[1.65]">
                    {t.modsNotInstalledBannerDesc}
                  </p>
                </div>

                {/* Guide & Online Warning */}
                <header className="space-y-2.5 pb-6 border-b border-white/[0.08]">
                  <h2 className="text-[18px] font-medium leading-[1.4] text-[#ededed]">
                    {t.modsTitle}
                  </h2>
                  <p className="text-[14px] text-[#a1a1a6] leading-[1.7] max-w-2xl">
                    {guideNote}
                  </p>

                  {onlineWarning && (
                    <div className="mt-3 p-3.5 rounded-xl bg-[#e0a346]/10 border border-[#e0a346]/30 text-[13px] text-[#f3ca82] leading-[1.65]">
                      {onlineWarning}
                    </div>
                  )}
                </header>

                {/* Core Prerequisites Preview */}
                <section className="space-y-3">
                  <h3 className="text-[14px] font-medium text-[#a1a1a6]">
                    {t.modsPrereqsHeading}
                  </h3>
                  {selectedCatalogGame.prerequisites.length === 0 ? (
                    <div className="border-y border-white/[0.08] py-4 space-y-1">
                      <div className="flex items-center gap-2.5 flex-wrap">
                        <span className="text-[15px] font-medium text-[#ededed]">
                          {t.modsNoPrereqTitle}
                        </span>
                        <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md bg-[#4cc38a]/12 border border-[#4cc38a]/30 text-[12px] font-medium text-[#7ee0b0]">
                          <CheckCircle2
                            className="w-3.5 h-3.5"
                            strokeWidth={1.75}
                          />
                          <span>{t.modsPrereqsReadyBadge}</span>
                        </span>
                      </div>
                      <p className="text-[13px] text-[#a1a1a6] leading-[1.6]">
                        {t.modsNoPrereqDesc}
                      </p>
                    </div>
                  ) : (
                    <div className="divide-y divide-white/[0.08] border-y border-white/[0.08]">
                      {selectedCatalogGame.prerequisites.map((req) => {
                        const desc =
                          lang === "ar"
                            ? req.descriptionAr
                            : req.descriptionEn;
                        const useCase =
                          lang === "ar" ? req.useCaseAr : req.useCaseEn;
                        return (
                          <div
                            key={req.id}
                            className="py-4 flex items-start justify-between gap-4 flex-wrap"
                          >
                            <div className="space-y-1.5 min-w-0 flex-1">
                              <div className="flex items-center gap-2 flex-wrap">
                                <bdi
                                  dir="ltr"
                                  className="text-[15px] font-medium text-[#ededed]"
                                >
                                  {req.name}
                                </bdi>
                                <span
                                  className={`px-2 py-0.5 rounded-md text-[12px] font-medium border ${
                                    req.autoInstallable
                                      ? "bg-[#4cc38a]/12 border-[#4cc38a]/30 text-[#7ee0b0]"
                                      : "bg-white/[0.05] border-white/[0.12] text-[#a1a1a6]"
                                  }`}
                                >
                                  {req.autoInstallable
                                    ? t.modsAutoInstallBadge
                                    : t.modsManualDropBadge}
                                </span>
                                {req.isSharedTool && (
                                  <span className="px-2 py-0.5 rounded-md bg-[#76b900]/10 border border-[#76b900]/25 text-[11px] font-medium text-[#b8e968]">
                                    {t.modsSharedToolBadge}
                                  </span>
                                )}
                              </div>
                              {useCase && (
                                <div className="text-[12px] font-medium text-[#c8c8ce] leading-[1.5]">
                                  {useCase}
                                </div>
                              )}
                              <p className="text-[13px] text-[#a1a1a6] leading-[1.6]">
                                {desc}
                              </p>
                            </div>

                            <button
                              type="button"
                              onClick={() => onOpenNexus(req.officialUrl)}
                              className="h-8 px-3 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.1] text-[12px] font-medium text-[#ededed] flex items-center gap-1.5 transition-colors cursor-pointer shrink-0"
                            >
                              <ExternalLink
                                className="w-3.5 h-3.5"
                                strokeWidth={1.75}
                              />
                              <span>{t.modsPrereqsDownloadOfficial}</span>
                            </button>
                          </div>
                        );
                      })}
                    </div>
                  )}
                </section>

                {/* Simple 3-Step Guide */}
                <section className="space-y-3">
                  <h3 className="text-[14px] font-medium text-[#a1a1a6]">
                    {t.modsStepsHeading}
                  </h3>
                  <ol className="divide-y divide-white/[0.08] border-y border-white/[0.08]">
                    <li className="py-3.5 flex items-start gap-3">
                      <span className="w-5 font-mono-data tabular-nums text-[13px] text-[#7e7e85] shrink-0 pt-0.5">
                        1.
                      </span>
                      <div className="space-y-0.5 min-w-0">
                        <div className="text-[15px] font-medium text-[#ededed]">
                          {t.modsStep1Title}
                        </div>
                        <p className="text-[13px] text-[#a1a1a6] leading-[1.65]">
                          {t.modsStep1Desc}
                        </p>
                      </div>
                    </li>
                    <li className="py-3.5 flex items-start gap-3">
                      <span className="w-5 font-mono-data tabular-nums text-[13px] text-[#7e7e85] shrink-0 pt-0.5">
                        2.
                      </span>
                      <div className="space-y-0.5 min-w-0">
                        <div className="text-[15px] font-medium text-[#ededed]">
                          {t.modsStep2Title}
                        </div>
                        <p className="text-[13px] text-[#a1a1a6] leading-[1.65]">
                          {t.modsStep2Desc}
                        </p>
                      </div>
                    </li>
                    <li className="py-3.5 flex items-start gap-3">
                      <span className="w-5 font-mono-data tabular-nums text-[13px] text-[#7e7e85] shrink-0 pt-0.5">
                        3.
                      </span>
                      <div className="space-y-0.5 min-w-0">
                        <div className="text-[15px] font-medium text-[#ededed]">
                          {t.modsStep3Title}
                        </div>
                        <p className="text-[13px] text-[#a1a1a6] leading-[1.65]">
                          {t.modsStep3Desc}
                        </p>
                      </div>
                    </li>
                  </ol>
                </section>

                <p className="text-[12px] text-[#7e7e85] pt-2 border-t border-white/[0.08] leading-[1.65]">
                  {t.modsSafetyFooter}
                </p>
              </div>

              {/* Side Action Rail */}
              <aside className="rounded-xl bg-[#1a1a1c] border border-white/[0.08] p-5 space-y-5 lg:sticky lg:top-6">
                <div className="space-y-2.5">
                  <button
                    type="button"
                    disabled={scanning}
                    onClick={onAddFolder}
                    className="w-full h-11 px-4 rounded-xl bg-[#76b900] hover:bg-[#85cf00] disabled:opacity-45 text-[#0c1106] font-semibold text-[13px] flex items-center justify-center gap-2 transition-colors cursor-pointer"
                  >
                    <FolderPlus className="w-4 h-4 shrink-0" strokeWidth={2} />
                    <span>{t.modsLocateGameFolderAction}</span>
                  </button>

                  <button
                    type="button"
                    onClick={() => onOpenNexus(selectedCatalogGame.nexusUrl)}
                    className="w-full h-10 px-4 rounded-xl bg-[#ededed] hover:bg-white text-[#141415] font-medium text-[13px] flex items-center justify-center gap-2 transition-colors cursor-pointer"
                  >
                    <ExternalLink
                      className="w-4 h-4 shrink-0"
                      strokeWidth={1.8}
                    />
                    <span>{t.modsOpenNexusDirect}</span>
                  </button>
                </div>

                <div className="pt-4 border-t border-white/[0.08] space-y-3 text-[13px]">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[#7e7e85]">
                      {t.modsSummaryEngine}
                    </span>
                    <bdi dir="ltr" className="font-mono-data text-[#ededed]">
                      {selectedCatalogGame.engineLabel}
                    </bdi>
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[#7e7e85]">
                      {t.modsSummaryDestination}
                    </span>
                    <bdi
                      dir="ltr"
                      className="font-mono-data text-[12px] text-[#a1a1a6] text-end truncate max-w-[165px]"
                      title={selectedCatalogGame.installDestinationHint}
                    >
                      {selectedCatalogGame.installDestinationHint}
                    </bdi>
                  </div>
                </div>
              </aside>
            </div>
          </div>
        </div>
      </div>
    );
  }

  // Grid View: installed games + full supported catalog
  const totalSupportedCount =
    supportedInstalledGameIds.size + catalogOnlyGames.length;
  const hasAnyVisible =
    sortedInstalled.length > 0 || filteredCatalogOnly.length > 0;

  const renderInstalledCard = (game: GameEntry) => {
    const art = artworks[game.id];
    const blocked = isBlocked(game);
    const unsupported = !blocked && !isCatalogSupported(game);
    const status = modStatuses[game.id];
    const modCount = status?.installedMods.length ?? 0;
    const coverKey = `inst:${game.id}`;
    const coverSrc =
      art?.coverDataUri ??
      (!failedCovers[coverKey]
        ? getSteamHeaderUrl(game.steamAppId, status?.coverUrl)
        : null);

    return (
      <button
        key={game.id}
        type="button"
        onClick={() => onSelectGame(game.id)}
        className={`group text-start rounded-xl overflow-hidden bg-[#1a1a1c] border transition-colors cursor-pointer focus-visible:outline-2 ${
          unsupported
            ? "border-white/[0.06] hover:border-white/[0.16] opacity-80"
            : "border-white/[0.08] hover:border-white/[0.24]"
        }`}
      >
        <div className="relative aspect-[460/215] w-full bg-[#111113] overflow-hidden">
          {coverSrc ? (
            <img
              src={coverSrc}
              alt={game.name}
              loading="lazy"
              onError={() =>
                setFailedCovers((prev) => ({ ...prev, [coverKey]: true }))
              }
              className={`w-full h-full object-cover ${
                blocked || unsupported ? "grayscale-[55%] opacity-70" : ""
              }`}
            />
          ) : (
            <div className="w-full h-full p-5 flex flex-col justify-between bg-[#18181b]">
              <span className="font-mono-data text-[11px] text-[#7e7e85]">
                {t.sourceLabels[game.source] ?? game.source}
              </span>
              <span className="text-[19px] font-medium text-[#ededed]/80 line-clamp-2 leading-[1.3]">
                <bdi>{game.name}</bdi>
              </span>
            </div>
          )}

          <div className="absolute inset-x-0 bottom-0 h-16 bg-gradient-to-t from-[#141415]/90 to-transparent pointer-events-none" />

          {blocked ? (
            <span className="absolute top-2.5 end-2.5 px-2.5 py-0.5 rounded-md bg-[#141415]/85 border border-[#e5484d]/45 text-[12px] font-medium text-[#f29ca0]">
              {t.blockedBadge}
            </span>
          ) : unsupported ? (
            <span className="absolute top-2.5 end-2.5 inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-md bg-[#141415]/85 border border-white/[0.14] text-[12px] font-medium text-[#a1a1a6]">
              <Lock className="w-3 h-3 shrink-0" strokeWidth={1.8} />
              <span>{t.modsUnsupportedBadge}</span>
            </span>
          ) : modCount > 0 ? (
            <span className="absolute top-2.5 end-2.5 px-2.5 py-0.5 rounded-md bg-[#141415]/85 border border-[#4cc38a]/45 text-[12px] font-medium text-[#7ee0b0] tabular-nums">
              {modCount} {t.navMods}
            </span>
          ) : (
            <span className="absolute top-2.5 end-2.5 inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-md bg-[#141415]/85 border border-white/[0.12] text-[12px] font-medium text-[#ededed]/90">
              <span className="w-1.5 h-1.5 rounded-full bg-[#76b900]" />
              <span>{t.modsOnPcBadge}</span>
            </span>
          )}
        </div>

        <div className="px-4 py-3 flex items-center justify-between gap-3">
          <span
            className={`text-[15px] font-medium truncate ${
              unsupported ? "text-[#a1a1a6]" : "text-[#ededed]"
            }`}
          >
            <bdi>{game.name}</bdi>
          </span>
          <span className="text-[12px] text-[#7e7e85] shrink-0">
            {unsupported ? t.modsUnsupportedCardAction : t.modsOpenGameAction}
          </span>
        </div>
      </button>
    );
  };

  const renderCatalogCard = (entry: ModCatalogGame) => {
    const coverKey = `cat:${entry.profileId}`;
    const coverSrc = failedCovers[coverKey]
      ? null
      : getSteamHeaderUrl(entry.steamAppId, entry.coverUrl);

    return (
      <button
        key={entry.profileId}
        type="button"
        onClick={() => setSelectedCatalogProfileId(entry.profileId)}
        className="group text-start rounded-xl overflow-hidden bg-[#1a1a1c] border border-white/[0.08] hover:border-white/[0.24] transition-colors cursor-pointer focus-visible:outline-2"
      >
        <div className="relative aspect-[460/215] w-full bg-[#111113] overflow-hidden">
          {coverSrc ? (
            <img
              src={coverSrc}
              alt={entry.name}
              loading="lazy"
              onError={() =>
                setFailedCovers((prev) => ({ ...prev, [coverKey]: true }))
              }
              className="w-full h-full object-cover"
            />
          ) : (
            <div className="w-full h-full p-5 flex flex-col justify-between bg-[#18181b]">
              <span className="font-mono-data text-[11px] text-[#7e7e85]">
                {entry.engineLabel}
              </span>
              <span className="text-[19px] font-medium text-[#ededed]/80 line-clamp-2 leading-[1.3]">
                <bdi>{entry.name}</bdi>
              </span>
            </div>
          )}

          <div className="absolute inset-x-0 bottom-0 h-16 bg-gradient-to-t from-[#141415]/90 to-transparent pointer-events-none" />

          <bdi
            dir="ltr"
            className="absolute top-2.5 end-2.5 px-2 py-0.5 rounded-md bg-[#141415]/85 border border-white/[0.1] font-mono-data text-[11px] text-[#a1a1a6]"
          >
            {entry.engineLabel}
          </bdi>
        </div>

        <div className="px-4 py-3 flex items-center justify-between gap-3">
          <span className="text-[15px] font-medium text-[#ededed] truncate">
            <bdi>{entry.name}</bdi>
          </span>
          <span className="text-[12px] text-[#7e7e85] shrink-0">
            {t.modsBrowseGameAction}
          </span>
        </div>
      </button>
    );
  };

  return (
    <div dir="ltr" className="flex-1 overflow-y-auto">
      <div
        dir={lang === "en" ? "ltr" : "rtl"}
        className="max-w-[1360px] mx-auto px-8 py-7 space-y-7"
      >
        {/* Header */}
        <div className="flex items-end justify-between gap-4 flex-wrap">
          <div className="space-y-1">
            <h1 className="text-[26px] font-medium leading-[1.3] text-[#ededed]">
              {t.navMods}
            </h1>
            <p className="text-[14px] text-[#a1a1a6] max-w-2xl">
              {t.modsPageSubtitle}
            </p>
          </div>

          <div className="flex items-center gap-2.5 flex-wrap">
            <div className="relative w-56">
              <Search
                className="w-4 h-4 text-[#7e7e85] absolute top-1/2 -translate-y-1/2 start-3 pointer-events-none"
                strokeWidth={1.6}
              />
              <input
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder={t.searchGames}
                className="w-full h-9 ps-9 pe-3 rounded-lg bg-[#1a1a1c] border border-white/[0.08] text-[14px] text-[#ededed] placeholder:text-[#7e7e85] focus:border-white/25"
              />
            </div>

            <button
              type="button"
              disabled={scanning}
              onClick={onAddFolder}
              className="h-9 px-3.5 rounded-lg bg-[#ededed] hover:bg-white disabled:opacity-45 text-[#141415] text-[14px] font-medium transition-colors cursor-pointer"
            >
              {t.addGame}
            </button>

            <button
              type="button"
              onClick={onScanGames}
              disabled={scanning}
              title={t.scanGames}
              className="h-9 px-3 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.08] text-[13px] font-medium text-[#ededed] inline-flex items-center gap-2 transition-colors cursor-pointer disabled:opacity-50"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 text-[#a1a1a6] ${scanning ? "animate-spin" : ""}`}
                strokeWidth={1.6}
              />
              <span>{t.scanGames}</span>
            </button>
          </div>
        </div>

        {/* Filter Bar */}
        <div className="flex items-center gap-2 border-b border-white/[0.08] pb-4 flex-wrap">
          <button
            type="button"
            onClick={() => setFilterMode("all")}
            className={`h-8 px-3.5 rounded-lg text-[13px] font-medium transition-colors cursor-pointer inline-flex items-center gap-2 ${
              filterMode === "all"
                ? "bg-white/[0.1] text-[#ededed]"
                : "text-[#a1a1a6] hover:text-[#ededed] hover:bg-white/[0.04]"
            }`}
          >
            <span>{t.modsFilterAll}</span>
            <span className="font-mono-data tabular-nums text-[12px] text-[#7e7e85]">
              {totalSupportedCount}
            </span>
          </button>

          <button
            type="button"
            onClick={() => setFilterMode("installed")}
            className={`h-8 px-3.5 rounded-lg text-[13px] font-medium transition-colors cursor-pointer inline-flex items-center gap-2 ${
              filterMode === "installed"
                ? "bg-white/[0.1] text-[#ededed]"
                : "text-[#a1a1a6] hover:text-[#ededed] hover:bg-white/[0.04]"
            }`}
          >
            <span>{t.modsFilterInstalled}</span>
            <span className="font-mono-data tabular-nums text-[12px] text-[#7e7e85]">
              {games.length}
            </span>
          </button>
        </div>

        {/* Content Grids */}
        {!hasAnyVisible ? (
          <div className="py-24 text-center space-y-2">
            <p className="text-[17px] font-medium text-[#ededed]">
              {q ? t.modsSearchNoResultsTitle : t.emptyLibraryTitle}
            </p>
            <p className="text-[14px] text-[#a1a1a6] max-w-md mx-auto leading-[1.7]">
              {q ? t.modsSearchNoResultsHint : t.emptyLibraryHint}
            </p>
          </div>
        ) : filterMode === "installed" || q ? (
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-5">
            {sortedInstalled.map(renderInstalledCard)}
            {filteredCatalogOnly.map(renderCatalogCard)}
          </div>
        ) : (
          <div className="space-y-9">
            {sortedInstalled.length > 0 && (
              <section className="space-y-4">
                <div className="flex items-center gap-2.5">
                  <h2 className="text-[15px] font-medium text-[#ededed]">
                    {t.modsSectionInstalled}
                  </h2>
                  <span className="font-mono-data tabular-nums text-[12px] text-[#7e7e85]">
                    {sortedInstalled.length}
                  </span>
                </div>
                <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-5">
                  {sortedInstalled.map(renderInstalledCard)}
                </div>
              </section>
            )}

            {filteredCatalogOnly.length > 0 && (
              <section className="space-y-4">
                <div className="flex items-center gap-2.5">
                  <h2 className="text-[15px] font-medium text-[#ededed]">
                    {t.modsSectionSupported}
                  </h2>
                  <span className="font-mono-data tabular-nums text-[12px] text-[#7e7e85]">
                    {filteredCatalogOnly.length}
                  </span>
                </div>
                <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-5">
                  {filteredCatalogOnly.map(renderCatalogCard)}
                </div>
              </section>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
