import { useMemo, useState } from "react";
import { RefreshCw, Search, X } from "lucide-react";
import type { Dictionary, Lang } from "../i18n";
import {
  isHybridWarning,
  resolveSteamCoverUrl,
  type ArabicCatalog,
  type ArabicPatchEntry,
  type ArabicPatchManifest,
  type DownloadProgressEvent,
  type GameEntry,
} from "../types";
import { DownloadProgressBar } from "./DownloadProgressBar";

export interface ArabicDefenderNotice {
  kind: "threat" | "unavailable";
  gameName: string;
  sourceUrl: string | null;
}

export interface ArabicInstallNoteNotice {
  gameName: string;
  message: string;
}

interface ArabicPatchesViewProps {
  t: Dictionary;
  lang: Lang;
  catalog: ArabicCatalog | null;
  loading: boolean;
  games: GameEntry[];
  installedManifests: ArabicPatchManifest[];
  busyPatchKey: string | null;
  downloadProgress?: DownloadProgressEvent | null;
  defenderNotice: ArabicDefenderNotice | null;
  onDismissDefenderNotice: () => void;
  installNote: ArabicInstallNoteNotice | null;
  onDismissInstallNote: () => void;
  onRefresh: () => void;
  onInstallEntry: (entry: ArabicPatchEntry, detectedGameRoot: string | null) => void;
  onRunInstaller: (entry: ArabicPatchEntry, detectedGameRoot: string | null) => void;
  onUninstallPatch: (patchKey: string) => void;
  onInstallLocalPatch: () => void;
  onOpenExternal: (url: string) => void;
}

function isInstallerEntry(entry: ArabicPatchEntry): boolean {
  const kind = (entry.archiveType ?? "").trim().toLowerCase();
  return kind === "installer" || kind === "exe";
}

function normalizeName(s: string): string {
  return s.toLowerCase().replace(/[^a-z0-9]/g, "");
}

export function ArabicPatchesView({
  t,
  lang,
  catalog,
  loading,
  games,
  installedManifests,
  busyPatchKey,
  downloadProgress = null,
  defenderNotice,
  onDismissDefenderNotice,
  installNote,
  onDismissInstallNote,
  onRefresh,
  onInstallEntry,
  onRunInstaller,
  onUninstallPatch,
  onInstallLocalPatch,
  onOpenExternal,
}: ArabicPatchesViewProps) {
  const [query, setQuery] = useState("");
  const [failedCovers, setFailedCovers] = useState<Record<string, boolean>>({});

  const manifestMap = useMemo(() => {
    const map = new Map<string, ArabicPatchManifest>();
    for (const m of installedManifests) {
      map.set(m.patchKey, m);
    }
    return map;
  }, [installedManifests]);

  const { installedEntries, catalogOnlyEntries, sortedFilteredEntries, matchedGameById } =
    useMemo(() => {
      const matched = new Map<string, GameEntry>();
      for (const entry of catalog?.games ?? []) {
        let found: GameEntry | undefined;
        if (entry.steamAppId) {
          found = games.find((g) => g.steamAppId === entry.steamAppId);
        }
        if (!found) {
          const target = normalizeName(entry.name);
          if (target) {
            found = games.find((g) => normalizeName(g.name) === target);
          }
        }
        if (found) matched.set(entry.id, found);
      }

      const q = query.trim().toLowerCase();
      const filtered = (catalog?.games ?? []).filter((entry) => {
        if (!q) return true;
        return (
          entry.name.toLowerCase().includes(q) ||
          entry.translator.toLowerCase().includes(q)
        );
      });

      const onPc: ArabicPatchEntry[] = [];
      const rest: ArabicPatchEntry[] = [];
      for (const entry of filtered) {
        if (matched.has(entry.id) || manifestMap.has(entry.id)) {
          onPc.push(entry);
        } else {
          rest.push(entry);
        }
      }
      // Put already-patched games at the very top of the installed section
      onPc.sort((a, b) => {
        const ai = manifestMap.has(a.id) ? 0 : 1;
        const bi = manifestMap.has(b.id) ? 0 : 1;
        if (ai !== bi) return ai - bi;
        return a.name.localeCompare(b.name);
      });

      return {
        installedEntries: onPc,
        catalogOnlyEntries: rest,
        sortedFilteredEntries: [...onPc, ...rest],
        matchedGameById: matched,
      };
    }, [catalog, games, manifestMap, query]);

  const localOnlyManifests = installedManifests.filter(
    (m) => !(catalog?.games ?? []).some((e) => e.id === m.patchKey)
  );

  const renderEntryCard = (entry: ArabicPatchEntry) => {
    const matchedGame = matchedGameById.get(entry.id) ?? null;
    const installed = manifestMap.get(entry.id);
    const isInstaller = isInstallerEntry(entry);
    const isBusy = busyPatchKey === entry.id;
    const isHybrid = Boolean(
      matchedGame && isHybridWarning(matchedGame.anticheat)
    );
    const rawCoverSrc = resolveSteamCoverUrl(entry.steamAppId, entry.coverUrl);
    const coverSrc = failedCovers[entry.id] ? null : rawCoverSrc;

    return (
      <article
        key={entry.id}
        className="rounded-xl overflow-hidden bg-[#1a1a1c] border border-white/[0.08] flex flex-col"
      >
        {/* Game cover — the single visual moment on each card */}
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

          {installed && (
            <span className="absolute top-3 end-3 px-2 py-0.5 rounded-md bg-[#141415]/90 border border-[#4cc38a]/40 text-[12px] font-medium text-[#7ee0b0]">
              {t.arabicInstalledBadge}
            </span>
          )}
        </div>

        {/* Quiet card body */}
        <div className="p-4 flex-1 flex flex-col justify-between gap-4">
          <div className="space-y-2">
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

            <div className="flex items-center gap-2 text-[13px] text-[#a1a1a6] flex-wrap">
              {matchedGame && !installed && (
                <>
                  <span className="inline-flex items-center gap-1.5 text-[#ededed]/85">
                    <span className="w-1.5 h-1.5 rounded-full bg-[#76b900]" />
                    <span>{t.arabicDetectedOnPc}</span>
                  </span>
                  {(entry.translator || entry.sourceUrl) && (
                    <span className="text-white/15">·</span>
                  )}
                </>
              )}
              {entry.translator && (
                <span className="truncate">
                  <bdi>{entry.translator}</bdi>
                </span>
              )}
              {entry.sourceUrl && (
                <>
                  <span className="text-white/15">·</span>
                  <button
                    type="button"
                    onClick={() => onOpenExternal(entry.sourceUrl!)}
                    className="text-[#a1a1a6] hover:text-[#ededed] underline underline-offset-4 decoration-white/20 hover:decoration-white/50 transition-colors cursor-pointer"
                  >
                    {t.arabicSourceLink}
                  </button>
                </>
              )}
            </div>

            {entry.notes && (
              <p className="text-[13px] text-[#7e7e85] leading-[1.65]">
                {entry.notes}
              </p>
            )}

            {isHybrid && (
              <p className="text-[12px] text-[#e0a346]/90 leading-[1.6]">
                {t.hybridWarningShort}
              </p>
            )}
          </div>

          <div className="space-y-2">
            {installed ? (
              <button
                type="button"
                disabled={busyPatchKey !== null}
                onClick={() => onUninstallPatch(entry.id)}
                className="w-full h-9 px-3 rounded-lg bg-transparent hover:bg-[#e5484d]/10 border border-[#e5484d]/30 text-[13px] font-medium text-[#f29ca0] transition-colors cursor-pointer disabled:opacity-45"
              >
                {isBusy ? t.arabicRemoving : t.arabicRemoveAction}
              </button>
            ) : isInstaller ? (
              <button
                type="button"
                disabled={busyPatchKey !== null}
                onClick={() =>
                  onRunInstaller(
                    entry,
                    matchedGame ? matchedGame.rootDir : null
                  )
                }
                className={`w-full h-9 px-3 rounded-lg text-[13px] font-medium transition-colors cursor-pointer disabled:opacity-45 ${
                  matchedGame
                    ? "bg-[#ededed] hover:bg-white text-[#141415]"
                    : "bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.08] text-[#ededed]"
                }`}
              >
                {isBusy
                  ? t.arabicRunningInstaller
                  : matchedGame
                    ? t.arabicRunInstallerAction
                    : t.arabicPickFolderAndInstall}
              </button>
            ) : (
              <button
                type="button"
                disabled={busyPatchKey !== null}
                onClick={() =>
                  onInstallEntry(
                    entry,
                    matchedGame ? matchedGame.rootDir : null
                  )
                }
                className={`w-full h-9 px-3 rounded-lg text-[13px] font-medium transition-colors cursor-pointer disabled:opacity-45 ${
                  matchedGame
                    ? "bg-[#ededed] hover:bg-white text-[#141415]"
                    : "bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.08] text-[#ededed]"
                }`}
              >
                {isBusy
                  ? t.arabicInstalling
                  : matchedGame
                    ? t.arabicInstallAction
                    : t.arabicPickFolderAndInstall}
              </button>
            )}
            {isBusy && downloadProgress && (
              <DownloadProgressBar t={t} progress={downloadProgress} compact />
            )}
          </div>
        </div>
      </article>
    );
  };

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
              {t.arabicPageTitle}
            </h1>
            <p className="text-[14px] text-[#a1a1a6] leading-[1.65]">
              {t.arabicPageSubtitle}
            </p>
          </div>

          <div className="flex items-center gap-2 flex-wrap">
            {(catalog?.games?.length ?? 0) > 0 && (
              <div className="relative w-56">
                <Search
                  className="w-4 h-4 text-[#7e7e85] absolute top-1/2 -translate-y-1/2 start-3 pointer-events-none"
                  strokeWidth={1.5}
                />
                <input
                  type="text"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder={t.arabicSearchPlaceholder}
                  className="w-full h-9 ps-9 pe-3 rounded-lg bg-[#1a1a1c] border border-white/[0.08] text-[14px] text-[#ededed] placeholder:text-[#7e7e85] focus:border-white/25 transition-colors"
                />
              </div>
            )}

            <button
              type="button"
              disabled={busyPatchKey !== null}
              onClick={onInstallLocalPatch}
              className="h-9 px-3 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.08] text-[13px] font-medium text-[#ededed] transition-colors cursor-pointer disabled:opacity-45"
            >
              {t.arabicInstallLocal}
            </button>

            <button
              type="button"
              disabled={loading}
              onClick={onRefresh}
              title={t.arabicRefresh}
              className="h-9 px-3 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.08] text-[13px] font-medium text-[#ededed] inline-flex items-center gap-2 transition-colors cursor-pointer disabled:opacity-45"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 text-[#a1a1a6] ${loading ? "animate-spin" : ""}`}
                strokeWidth={1.6}
              />
              <span>{t.arabicRefresh}</span>
            </button>
          </div>
        </div>

        {/* Concise pre-install guidance for .exe installers, custom launchers, and in-game language switching */}
        <div className="px-4 py-3.5 rounded-xl bg-[#1a1a1c] border border-white/[0.08] space-y-1.5">
          <div className="text-[13px] font-medium text-[#ededed]">
            {t.arabicUsageGuideTitle}
          </div>
          <p className="text-[13px] text-[#a1a1a6] leading-[1.7]">
            {t.arabicUsageGuideBody}
          </p>
        </div>

        {/* Post-install translator instructions (shown after native .tarib direct install) */}
        {installNote && (
          <div className="p-4 rounded-xl bg-[#1a1a1c] border border-[#4cc38a]/35 flex items-start justify-between gap-4">
            <div className="space-y-1 min-w-0">
              <div className="text-[14px] font-medium text-[#4cc38a]">
                {t.arabicInstallNotesTitle} — <bdi>{installNote.gameName}</bdi>
              </div>
              <p className="text-[13px] text-[#ededed]/90 leading-[1.7] whitespace-pre-line">
                {installNote.message}
              </p>
            </div>
            <button
              type="button"
              onClick={onDismissInstallNote}
              aria-label={t.close}
              className="text-[#a1a1a6] hover:text-[#ededed] p-1 rounded-md cursor-pointer shrink-0"
            >
              <X className="w-4 h-4" strokeWidth={1.5} />
            </button>
          </div>
        )}

        {/* Windows Defender Guidance Callout (shown when Defender blocks an external .exe installer) */}
        {defenderNotice && (
          <div className="p-4 rounded-xl bg-[#1a1a1c] border border-[#e0a346]/35 space-y-3">
            <div className="flex items-start justify-between gap-4">
              <div className="space-y-1 min-w-0">
                <div className="text-[14px] font-medium text-[#e0a346]">
                  {defenderNotice.kind === "threat"
                    ? t.arabicDefenderThreatTitle
                    : t.arabicDefenderUnavailableTitle}{" "}
                  — <bdi>{defenderNotice.gameName}</bdi>
                </div>
                <p className="text-[13px] text-[#ededed]/85 leading-[1.65]">
                  {defenderNotice.kind === "threat"
                    ? t.arabicDefenderThreatDesc
                    : t.arabicDefenderUnavailableDesc}
                </p>
                <p className="text-[13px] text-[#a1a1a6] leading-[1.65]">
                  {t.arabicDefenderHint}
                </p>
              </div>
              <button
                type="button"
                onClick={onDismissDefenderNotice}
                aria-label={t.close}
                className="text-[#a1a1a6] hover:text-[#ededed] p-1 rounded-md cursor-pointer shrink-0"
              >
                <X className="w-4 h-4" strokeWidth={1.5} />
              </button>
            </div>
            {defenderNotice.sourceUrl && (
              <div>
                <button
                  type="button"
                  onClick={() => onOpenExternal(defenderNotice.sourceUrl!)}
                  className="h-8 px-3 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.1] text-[12px] font-medium text-[#ededed] transition-colors cursor-pointer"
                >
                  {t.arabicOpenOfficialSource}
                </button>
              </div>
            )}
          </div>
        )}

        {/* Main Content */}
        <div className="flex-1 space-y-8">
          {loading && !catalog ? (
            <div className="py-16 text-[14px] text-[#a1a1a6]">...</div>
          ) : sortedFilteredEntries.length === 0 ? (
            <div className="py-20 text-center space-y-2 max-w-lg mx-auto">
              <h2 className="text-[18px] font-medium text-[#ededed]">
                {t.arabicEmptyTitle}
              </h2>
              <p className="text-[14px] text-[#a1a1a6] leading-[1.7]">
                {t.arabicEmptyDesc}
              </p>
            </div>
          ) : query.trim() || installedEntries.length === 0 ? (
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-6">
              {sortedFilteredEntries.map(renderEntryCard)}
            </div>
          ) : (
            <div className="space-y-9">
              <section className="space-y-4">
                <div className="flex items-center gap-2.5">
                  <h2 className="text-[15px] font-medium text-[#ededed]">
                    {t.arabicSectionInstalled}
                  </h2>
                  <span className="font-mono-data tabular-nums text-[12px] text-[#7e7e85]">
                    {installedEntries.length}
                  </span>
                </div>
                <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-6">
                  {installedEntries.map(renderEntryCard)}
                </div>
              </section>

              {catalogOnlyEntries.length > 0 && (
                <section className="space-y-4">
                  <div className="flex items-center gap-2.5">
                    <h2 className="text-[15px] font-medium text-[#ededed]">
                      {t.arabicSectionCatalog}
                    </h2>
                    <span className="font-mono-data tabular-nums text-[12px] text-[#7e7e85]">
                      {catalogOnlyEntries.length}
                    </span>
                  </div>
                  <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-6">
                    {catalogOnlyEntries.map(renderEntryCard)}
                  </div>
                </section>
              )}
            </div>
          )}

          {/* Locally installed patches */}
          {localOnlyManifests.length > 0 && (
            <section className="space-y-3 pt-4 border-t border-white/[0.08]">
              <h2 className="text-[15px] font-medium text-[#ededed]">
                {t.arabicInstalledLocalTitle}
              </h2>
              <div className="divide-y divide-white/[0.08] border-y border-white/[0.08]">
                {localOnlyManifests.map((m) => (
                  <div
                    key={m.patchKey}
                    className="py-3 flex items-center justify-between gap-4"
                  >
                    <div className="min-w-0 space-y-0.5">
                      <div className="text-[14px] font-medium text-[#ededed] truncate">
                        <bdi>{m.gameName}</bdi>
                      </div>
                      <div className="font-mono-data text-[12px] text-[#7e7e85] truncate">
                        {m.installDir}
                      </div>
                    </div>
                    <button
                      type="button"
                      disabled={busyPatchKey !== null}
                      onClick={() => onUninstallPatch(m.patchKey)}
                      className="h-8 px-3 rounded-lg hover:bg-[#e5484d]/10 disabled:opacity-45 border border-[#e5484d]/30 text-[12px] font-medium text-[#f29ca0] shrink-0 transition-colors cursor-pointer"
                    >
                      {busyPatchKey === m.patchKey
                        ? t.arabicRemoving
                        : t.arabicRemoveAction}
                    </button>
                  </div>
                ))}
              </div>
            </section>
          )}
        </div>

        {/* Quiet footer */}
        <footer className="pt-4 border-t border-white/[0.08] flex items-center justify-between gap-4 flex-wrap text-[13px] text-[#7e7e85]">
          <p className="leading-[1.65]">{t.arabicFooterNotice}</p>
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
