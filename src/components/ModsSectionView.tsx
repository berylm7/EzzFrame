import { useState } from "react";
import { ArrowLeft, Play, RefreshCw, Search } from "lucide-react";
import { GameModsTab } from "./GameModsTab";
import type { Dictionary, Lang } from "../i18n";
import type {
  GameAnalysis,
  GameArtwork,
  GameEntry,
  GameModStatus,
} from "../types";

interface ModsSectionViewProps {
  t: Dictionary;
  lang: Lang;
  games: GameEntry[];
  artworks: Record<string, GameArtwork>;
  analyses: Record<string, GameAnalysis>;
  modStatuses: Record<string, GameModStatus>;
  selectedGameId: string | null;
  scanning: boolean;
  busyOp: string | null;
  onSelectGame: (gameId: string | null) => void;
  onScanGames: () => void;
  onAddFolder: () => void;
  onOpenNexus: (url: string) => void;
  onPickAndInstallMod: (gameId: string) => void;
  onInstallPrerequisite: (gameId: string, prerequisiteId: string) => void;
  onUninstallMod: (gameId: string, modId: string) => void;
  onOpenFolder: (path: string) => void;
  onLaunchGame: (game: GameEntry) => void;
}

export function ModsSectionView({
  t,
  lang,
  games,
  artworks,
  analyses,
  modStatuses,
  selectedGameId,
  scanning,
  busyOp,
  onSelectGame,
  onScanGames,
  onAddFolder,
  onOpenNexus,
  onPickAndInstallMod,
  onInstallPrerequisite,
  onUninstallMod,
  onOpenFolder,
  onLaunchGame,
}: ModsSectionViewProps) {
  const [query, setQuery] = useState("");

  const isBlocked = (g: GameEntry) =>
    Boolean(analyses[g.id]?.anticheat?.detected || g.anticheat?.detected);

  const selectedGame = selectedGameId
    ? games.find((g) => g.id === selectedGameId) ?? null
    : null;

  if (selectedGame) {
    const blocked = isBlocked(selectedGame);
    const blockedNames =
      analyses[selectedGame.id]?.anticheat?.names?.length
        ? analyses[selectedGame.id].anticheat.names
        : selectedGame.anticheat?.names ?? [];
    const artwork = artworks[selectedGame.id];
    const status = modStatuses[selectedGame.id] ?? null;

    return (
      <div dir="ltr" className="flex-1 overflow-y-auto">
        <div dir="rtl">
          <div className="relative h-48 w-full bg-[#0f0f10] overflow-hidden border-b border-white/[0.08]">
            {(artwork?.heroDataUri || artwork?.coverDataUri) && (
              <img
                src={artwork.heroDataUri ?? artwork.coverDataUri ?? ""}
                alt=""
                className={`w-full h-full object-cover object-center ${
                  blocked ? "grayscale-[65%] opacity-35" : "opacity-45"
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

                {!blocked && (status?.installedMods.length ?? 0) > 0 && (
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
            ) : (
              <GameModsTab
                t={t}
                lang={lang}
                status={status}
                busyOp={busyOp}
                onOpenNexus={onOpenNexus}
                onPickAndInstallMod={() => onPickAndInstallMod(selectedGame.id)}
                onInstallPrerequisite={(pid) =>
                  onInstallPrerequisite(selectedGame.id, pid)
                }
                onUninstallMod={(modId) =>
                  onUninstallMod(selectedGame.id, modId)
                }
                onOpenFolder={() => onOpenFolder(selectedGame.rootDir)}
              />
            )}
          </div>
        </div>
      </div>
    );
  }

  const filtered = games
    .filter((g) => {
      const q = query.trim().toLowerCase();
      if (q && !g.name.toLowerCase().includes(q)) return false;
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
      <div dir="rtl" className="max-w-[1360px] mx-auto px-8 py-7 space-y-6">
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
              aria-label={t.scanGames}
              className="h-9 w-9 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.08] text-[#a1a1a6] hover:text-[#ededed] flex items-center justify-center transition-colors cursor-pointer disabled:opacity-50"
            >
              <RefreshCw
                className={`w-4 h-4 ${scanning ? "animate-spin" : ""}`}
                strokeWidth={1.5}
              />
            </button>
          </div>
        </div>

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
              const modCount = modStatuses[game.id]?.installedMods.length ?? 0;

              return (
                <button
                  key={game.id}
                  type="button"
                  onClick={() => onSelectGame(game.id)}
                  className="group text-start rounded-xl overflow-hidden bg-[#1a1a1c] border border-white/[0.08] hover:border-white/[0.24] transition-colors cursor-pointer focus-visible:outline-2"
                >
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
                    ) : modCount > 0 ? (
                      <span className="absolute top-2.5 end-2.5 px-2.5 py-0.5 rounded-md bg-[#141415]/85 border border-[#4cc38a]/45 text-[12px] font-medium text-[#7ee0b0] tabular-nums">
                        {modCount} {t.navMods}
                      </span>
                    ) : null}
                  </div>

                  <div className="px-4 py-3 flex items-center justify-between gap-3">
                    <span className="text-[15px] font-medium text-[#ededed] truncate">
                      <bdi>{game.name}</bdi>
                    </span>
                    <span className="text-[12px] text-[#7e7e85] shrink-0">
                      {t.modsOpenGameAction}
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
