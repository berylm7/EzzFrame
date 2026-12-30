import { useEffect, useState } from "react";
import { Archive, FolderOpen, RefreshCw, RotateCcw, Search } from "lucide-react";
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
  onRefresh: () => void;
  onInstallEntry: (
    entry: SaveFileEntry,
    resolvedDir: string | null,
    matchedGameId: string | null
  ) => void;
  onRestoreSave: (saveKey: string) => void;
  onInstallLocalSave: () => void;
  onExportLocalSave: () => void;
  onOpenFolder: (path: string) => void;
  onOpenExternal: (url: string) => void;
}

function normalizeName(s: string): string {
  return s.toLowerCase().replace(/[^a-z0-9]/g, "");
}

export function SaveFilesView({
  t,
  catalog,
  loading,
  games,
  installedManifests,
  busySaveKey,
  onRefresh,
  onInstallEntry,
  onRestoreSave,
  onInstallLocalSave,
  onExportLocalSave,
  onOpenFolder,
  onOpenExternal,
}: SaveFilesViewProps) {
  const [query, setQuery] = useState("");
  const [failedCovers, setFailedCovers] = useState<Record<string, boolean>>({});
  const [resolvedPaths, setResolvedPaths] = useState<
    Record<string, ResolvedSavePath>
  >({});

  const manifestMap = new Map<string, SaveFileManifest>();
  for (const m of installedManifests) {
    manifestMap.set(m.saveKey, m);
  }

  const findInstalledGame = (entry: SaveFileEntry): GameEntry | null => {
    if (entry.steamAppId) {
      const byId = games.find((g) => g.steamAppId === entry.steamAppId);
      if (byId) return byId;
    }
    const target = normalizeName(entry.name);
    if (!target) return null;
    return games.find((g) => normalizeName(g.name) === target) ?? null;
  };

  // Auto-resolve save directories for catalog entries so cards know if the save path is ready
  useEffect(() => {
    const entries = catalog?.saves ?? [];
    if (entries.length === 0) return;
    let cancelled = false;
    for (const entry of entries) {
      if (!entry.savePath?.trim()) continue;
      const matched =
        (entry.steamAppId
          ? games.find((g) => g.steamAppId === entry.steamAppId)
          : undefined) ??
        games.find((g) => normalizeName(g.name) === normalizeName(entry.name));
      api
        .resolveSavePath(
          entry.savePath,
          entry.steamAppId ?? null,
          matched?.rootDir ?? null
        )
        .then((res) => {
          if (!cancelled) {
            setResolvedPaths((prev) => ({ ...prev, [entry.id]: res }));
          }
        })
        .catch(() => {});
    }
    return () => {
      cancelled = true;
    };
  }, [catalog, games]);

  const catalogEntries = (catalog?.saves ?? []).filter((entry) => {
    const q = query.trim().toLowerCase();
    if (!q) return true;
    return (
      entry.name.toLowerCase().includes(q) ||
      entry.title.toLowerCase().includes(q) ||
      entry.author.toLowerCase().includes(q) ||
      entry.tags.some((tag) => tag.toLowerCase().includes(q))
    );
  });

  const localOnlyManifests = installedManifests.filter(
    (m) => !(catalog?.saves ?? []).some((e) => e.id === m.saveKey)
  );

  return (
    <div dir="ltr" className="flex-1 overflow-y-auto">
      <div dir="rtl" className="max-w-[1360px] mx-auto px-8 py-8 space-y-8 flex flex-col min-h-full">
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
            {(catalog?.saves?.length ?? 0) > 0 && (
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
          ) : catalogEntries.length === 0 ? (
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
              {catalogEntries.map((entry) => {
                const matchedGame = findInstalledGame(entry);
                const installed = manifestMap.get(entry.id);
                const resolved = resolvedPaths[entry.id];
                const effectiveDir =
                  installed?.targetDir ?? resolved?.resolvedDir ?? null;
                const dirExists = installed ? true : Boolean(resolved?.exists);
                const isBusy = busySaveKey === entry.id;

                const safeCoverUrl =
                  entry.coverUrl && entry.coverUrl.trim().startsWith("https://")
                    ? entry.coverUrl.trim()
                    : null;
                const safeSteamId =
                  entry.steamAppId && /^\d+$/.test(entry.steamAppId.trim())
                    ? entry.steamAppId.trim()
                    : null;
                const rawCoverSrc =
                  safeCoverUrl ||
                  (safeSteamId
                    ? `https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/${safeSteamId}/header.jpg`
                    : null);
                const coverSrc = failedCovers[entry.id] ? null : rawCoverSrc;

                return (
                  <article
                    key={entry.id}
                    className="rounded-xl overflow-hidden bg-[#1a1a1c] border border-white/[0.08] flex flex-col"
                  >
                    {/* Game cover */}
                    <div className="relative aspect-[460/215] w-full bg-[#0f0f10] overflow-hidden">
                      {coverSrc ? (
                        <img
                          src={coverSrc}
                          alt={entry.name}
                          onError={() =>
                            setFailedCovers((prev) => ({
                              ...prev,
                              [entry.id]: true,
                            }))
                          }
                          className="w-full h-full object-cover"
                        />
                      ) : (
                        <div className="w-full h-full p-4 flex items-end bg-[#18181b]">
                          <span className="text-[18px] font-medium text-[#ededed]/85 line-clamp-2">
                            <bdi>{entry.name}</bdi>
                          </span>
                        </div>
                      )}
                      <div className="absolute inset-x-0 bottom-0 h-16 bg-gradient-to-t from-[#1a1a1c] to-transparent pointer-events-none" />

                      {installed ? (
                        <span className="absolute top-3 end-3 px-2.5 py-0.5 rounded-md bg-[#141415]/90 border border-[#4cc38a]/40 text-[12px] font-medium text-[#7ee0b0]">
                          {t.savesInstalledBadge}
                        </span>
                      ) : resolved?.exists ? (
                        <span className="absolute top-3 end-3 px-2.5 py-0.5 rounded-md bg-[#141415]/90 border border-white/[0.12] text-[12px] font-medium text-[#ededed]">
                          {t.savesPathDetectedBadge}
                        </span>
                      ) : matchedGame ? (
                        <span className="absolute top-3 end-3 px-2.5 py-0.5 rounded-md bg-[#141415]/90 border border-white/[0.12] text-[12px] font-medium text-[#ededed]">
                          {t.arabicDetectedOnPc}
                        </span>
                      ) : null}
                    </div>

                    {/* Card body */}
                    <div className="p-4 flex-1 flex flex-col justify-between gap-4">
                      <div className="space-y-2.5">
                        <div className="space-y-0.5">
                          <div className="flex items-baseline justify-between gap-3">
                            <h3 className="text-[16px] font-medium leading-[1.35] text-[#ededed] truncate">
                              <bdi>{entry.name}</bdi>
                            </h3>
                            {entry.version && (
                              <bdi
                                dir="ltr"
                                className="font-mono-data text-[12px] text-[#7e7e85] shrink-0"
                              >
                                v{entry.version}
                              </bdi>
                            )}
                          </div>
                          {entry.title && (
                            <p className="text-[14px] text-[#ededed]/85 leading-[1.5]">
                              <bdi>{entry.title}</bdi>
                            </p>
                          )}
                        </div>

                        {entry.tags.length > 0 && (
                          <div className="flex items-center gap-1.5 flex-wrap">
                            {entry.tags.map((tag) => (
                              <span
                                key={tag}
                                className="px-2 py-0.5 rounded-md bg-white/[0.05] border border-white/[0.08] text-[11px] font-medium text-[#a1a1a6]"
                              >
                                <bdi>{tag}</bdi>
                              </span>
                            ))}
                          </div>
                        )}

                        <div className="flex items-center gap-2 text-[13px] text-[#a1a1a6] flex-wrap">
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

                        {entry.notes && (
                          <p className="text-[13px] text-[#7e7e85] leading-[1.65]">
                            {entry.notes}
                          </p>
                        )}

                        {entry.steamCloudWarning && (
                          <p className="text-[12px] text-[#e9c486] leading-[1.55]">
                            {t.savesSteamCloudNote}
                          </p>
                        )}
                      </div>

                      <div className="flex items-center gap-2">
                        {installed ? (
                          <button
                            type="button"
                            disabled={busySaveKey !== null}
                            onClick={() => onRestoreSave(entry.id)}
                            className="flex-1 h-9 px-3 rounded-lg bg-transparent hover:bg-[#e5484d]/10 border border-[#e5484d]/30 text-[13px] font-medium text-[#f29ca0] flex items-center justify-center gap-1.5 transition-colors cursor-pointer disabled:opacity-45"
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
                            className={`flex-1 h-9 px-3 rounded-lg text-[13px] font-medium transition-colors cursor-pointer disabled:opacity-45 ${
                              resolved?.resolvedDir
                                ? "bg-[#76b900] hover:bg-[#85cf00] text-[#0c1106] font-semibold"
                                : "bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.08] text-[#ededed]"
                            }`}
                          >
                            {isBusy
                              ? t.savesInstalling
                              : resolved?.resolvedDir
                                ? t.savesInstallAction
                                : t.savesPickFolderAndInstall}
                          </button>
                        )}

                        {effectiveDir && dirExists && (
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
                  </article>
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
