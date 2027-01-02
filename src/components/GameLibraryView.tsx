import { useState } from "react";
import { FolderCog, RefreshCw, Search, X } from "lucide-react";
import type { Dictionary, Lang } from "../i18n";
import {
  isHybridWarning,
  isOnlineBlocked,
  type GameAnalysis,
  type GameArtwork,
  type GameEntry,
  type MfgUnlockerGameStatus,
  type OptiScalerGameStatus,
} from "../types";

interface GameLibraryViewProps {
  t: Dictionary;
  lang: Lang;
  games: GameEntry[];
  artworks: Record<string, GameArtwork>;
  analyses: Record<string, GameAnalysis>;
  optiStatuses: Record<string, OptiScalerGameStatus>;
  mfgStatuses: Record<string, MfgUnlockerGameStatus>;
  swappedGameIds: Record<string, boolean>;
  scanning: boolean;
  restoringAll: boolean;
  hasAnyModified: boolean;
  customScanDirs: string[];
  onOpenGame: (id: string) => void;
  onScanGames: () => void;
  onAddFolder: () => void;
  onAddCustomScanDir: () => void;
  onRemoveCustomScanDir: (dir: string) => void;
  onRestoreAll: () => void;
}

export function GameLibraryView({
  t,
  lang,
  games,
  artworks,
  analyses,
  optiStatuses,
  mfgStatuses,
  swappedGameIds,
  scanning,
  restoringAll,
  hasAnyModified,
  customScanDirs,
  onOpenGame,
  onScanGames,
  onAddFolder,
  onAddCustomScanDir,
  onRemoveCustomScanDir,
  onRestoreAll,
}: GameLibraryViewProps) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<"all" | "safe" | "installed">("all");
  const [showCustomDirs, setShowCustomDirs] = useState(false);
  const [confirmRestoreAll, setConfirmRestoreAll] = useState(false);

  const isBlocked = (g: GameEntry) =>
    isOnlineBlocked(analyses[g.id]?.anticheat) || isOnlineBlocked(g.anticheat);
  const isHybrid = (g: GameEntry) =>
    !isBlocked(g) &&
    (isHybridWarning(analyses[g.id]?.anticheat) || isHybridWarning(g.anticheat));

  const isGameModified = (g: GameEntry) =>
    Boolean(
      analyses[g.id]?.installed ||
        analyses[g.id]?.hasSwappedDlls ||
        swappedGameIds[g.id] ||
        optiStatuses[g.id]?.installed ||
        mfgStatuses[g.id]?.installed
    );

  const filtered = games
    .filter((g) => {
      const q = query.trim().toLowerCase();
      if (q && !g.name.toLowerCase().includes(q)) return false;
      const blocked = isBlocked(g);
      const installed = isGameModified(g);
      if (filter === "safe") return !blocked;
      if (filter === "installed") return installed;
      return true;
    })
    .sort((a, b) => {
      const ab = isBlocked(a) ? 1 : 0;
      const bb = isBlocked(b) ? 1 : 0;
      if (ab !== bb) return ab - bb;
      return a.name.localeCompare(b.name);
    });

  return (
    <div dir="ltr" className="flex-1 overflow-y-auto">
      <div
        dir={lang === "en" ? "ltr" : "rtl"}
        className="max-w-[1360px] mx-auto px-8 py-7 space-y-6"
      >
        {/* Clean Page Header & Action Strip */}
        <div className="flex items-end justify-between gap-4 flex-wrap">
          <div className="space-y-1">
            <h1 className="text-[26px] font-medium leading-[1.3] text-[#ededed]">
              {t.navLibrary}
            </h1>
            <div className="flex items-center gap-5 text-[14px]">
              {(
                [
                  ["all", t.filterAll],
                  ["safe", t.filterSafe],
                  ["installed", t.filterInstalled],
                ] as const
              ).map(([key, label]) => (
                <button
                  key={key}
                  type="button"
                  onClick={() => setFilter(key)}
                  className={`pb-1.5 border-b-2 transition-colors cursor-pointer ${
                    filter === key
                      ? "border-[#76b900] text-[#ededed] font-medium"
                      : "border-transparent text-[#a1a1a6] hover:text-[#ededed]"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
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

            <button
              type="button"
              onClick={() => setShowCustomDirs((v) => !v)}
              title={t.customFolders}
              aria-label={t.customFolders}
              className={`h-9 w-9 rounded-lg border flex items-center justify-center transition-colors cursor-pointer ${
                showCustomDirs
                  ? "bg-[#222225] border-white/20 text-[#ededed]"
                  : "bg-[#1a1a1c] border-white/[0.08] text-[#a1a1a6] hover:text-[#ededed]"
              }`}
            >
              <FolderCog className="w-4 h-4" strokeWidth={1.5} />
            </button>

            {hasAnyModified && (
              <button
                type="button"
                disabled={restoringAll}
                onClick={() => {
                  if (!confirmRestoreAll) {
                    setConfirmRestoreAll(true);
                    window.setTimeout(() => setConfirmRestoreAll(false), 4500);
                    return;
                  }
                  setConfirmRestoreAll(false);
                  onRestoreAll();
                }}
                className={`h-9 px-3 rounded-lg border text-[13px] font-medium transition-colors cursor-pointer disabled:opacity-50 ${
                  confirmRestoreAll
                    ? "bg-[#e5484d]/15 border-[#e5484d]/50 text-[#f29ca0]"
                    : "bg-[#1a1a1c] hover:bg-[#222225] border-white/[0.08] text-[#a1a1a6] hover:text-[#ededed]"
                }`}
              >
                {restoringAll
                  ? t.restoringAll
                  : confirmRestoreAll
                    ? t.restoreAllConfirm
                    : t.restoreAllAction}
              </button>
            )}
          </div>
        </div>

        {/* Optional Custom Scan Folders Drawer */}
        {showCustomDirs && (
          <div className="p-4 rounded-xl bg-[#1a1a1c] border border-white/[0.08] flex items-center justify-between gap-4 flex-wrap">
            <div className="flex items-center gap-3 flex-wrap min-w-0">
              <span className="text-[14px] text-[#a1a1a6]">
                {t.customFolders}:
              </span>
              {customScanDirs.length === 0 ? (
                <span className="text-[13px] text-[#7e7e85]">—</span>
              ) : (
                customScanDirs.map((dir) => (
                  <span
                    key={dir}
                    className="inline-flex items-center gap-2 px-2.5 py-1 rounded-lg bg-[#141415] border border-white/[0.08] text-[13px] text-[#ededed]"
                  >
                    <bdi dir="ltr" className="font-mono-data text-[12px]">
                      {dir}
                    </bdi>
                    <button
                      type="button"
                      disabled={scanning}
                      aria-label={t.removeGame}
                      onClick={() => onRemoveCustomScanDir(dir)}
                      className="text-[#7e7e85] hover:text-[#e5484d] disabled:opacity-45 cursor-pointer"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                  </span>
                ))
              )}
            </div>
            <button
              type="button"
              disabled={scanning}
              onClick={onAddCustomScanDir}
              className="h-8 px-3 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] disabled:opacity-45 text-[13px] font-medium text-[#ededed] cursor-pointer shrink-0"
            >
              + {t.addScanFolder}
            </button>
          </div>
        )}

        {/* Rectangular Cover-Art Game Grid */}
        {filtered.length === 0 ? (
          <div className="py-24 text-center space-y-2">
            <p className="text-[17px] font-medium text-[#ededed]">
              {t.emptyLibraryTitle}
            </p>
            <p className="text-[14px] text-[#a1a1a6] max-w-md mx-auto leading-[1.7]">
              {t.emptyLibraryHint}
            </p>
          </div>
        ) : (
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-5">
            {filtered.map((game) => {
              const art = artworks[game.id];
              const blocked = isBlocked(game);
              const hybrid = isHybrid(game);
              const installed = isGameModified(game);

              return (
                <button
                  key={game.id}
                  type="button"
                  onClick={() => onOpenGame(game.id)}
                  className="group text-start rounded-xl overflow-hidden bg-[#1a1a1c] border border-white/[0.08] hover:border-white/[0.24] transition-colors cursor-pointer focus-visible:outline-2"
                >
                  {/* Wide rectangular cover art (Steam 460x215 proportion) */}
                  <div className="relative aspect-[460/215] w-full bg-[#111113] overflow-hidden">
                    {art?.coverDataUri ? (
                      <img
                        src={art.coverDataUri}
                        alt={game.name}
                        className={`w-full h-full object-cover ${
                          blocked ? "grayscale-[55%] opacity-75" : ""
                        }`}
                      />
                    ) : (
                      /* Clean editorial typographic cover for non-Steam / manual titles */
                      <div className="w-full h-full p-5 flex flex-col justify-between bg-[#18181b]">
                        <span className="font-mono-data text-[11px] text-[#7e7e85]">
                          {t.sourceLabels[game.source] ?? game.source}
                        </span>
                        <span className="text-[19px] font-medium text-[#ededed]/80 line-clamp-2 leading-[1.3]">
                          <bdi>{game.name}</bdi>
                        </span>
                      </div>
                    )}

                    {/* Subtle dark scrim strictly for legibility */}
                    <div className="absolute inset-x-0 bottom-0 h-16 bg-gradient-to-t from-[#141415]/90 to-transparent pointer-events-none" />

                    {/* Quiet status text — zero shield/icon spam */}
                    {blocked ? (
                      <span className="absolute top-2.5 end-2.5 px-2.5 py-0.5 rounded-md bg-[#141415]/85 border border-[#e5484d]/45 text-[12px] font-medium text-[#f29ca0]">
                        {t.blockedBadge}
                      </span>
                    ) : installed ? (
                      <span className="absolute top-2.5 end-2.5 px-2.5 py-0.5 rounded-md bg-[#141415]/85 border border-[#4cc38a]/45 text-[12px] font-medium text-[#7ee0b0]">
                        {t.installedBadge}
                      </span>
                    ) : hybrid ? (
                      <span className="absolute top-2.5 end-2.5 px-2.5 py-0.5 rounded-md bg-[#141415]/85 border border-[#e0a346]/35 text-[12px] font-medium text-[#f3ca82]">
                        {t.hybridBadge}
                      </span>
                    ) : null}
                  </div>

                  {/* Clean footer strip */}
                  <div className="px-4 py-3 flex items-center justify-between gap-3">
                    <span className="text-[15px] font-medium text-[#ededed] truncate">
                      <bdi>{game.name}</bdi>
                    </span>
                    <span className="text-[12px] text-[#7e7e85] shrink-0">
                      {t.sourceLabels[game.source] ?? game.source}
                    </span>
                  </div>
                </button>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
