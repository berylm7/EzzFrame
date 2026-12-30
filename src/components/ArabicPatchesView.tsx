import { useState } from "react";
import {
  ExternalLink,
  FolderPlus,
  RefreshCw,
  Search,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import type { Dictionary } from "../i18n";
import type {
  ArabicCatalog,
  ArabicPatchEntry,
  ArabicPatchManifest,
  GameEntry,
} from "../types";

interface ArabicPatchesViewProps {
  t: Dictionary;
  catalog: ArabicCatalog | null;
  loading: boolean;
  games: GameEntry[];
  installedManifests: ArabicPatchManifest[];
  busyPatchKey: string | null;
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
  catalog,
  loading,
  games,
  installedManifests,
  busyPatchKey,
  onRefresh,
  onInstallEntry,
  onRunInstaller,
  onUninstallPatch,
  onInstallLocalPatch,
  onOpenExternal,
}: ArabicPatchesViewProps) {
  const [query, setQuery] = useState("");
  const [pendingInstaller, setPendingInstaller] = useState<{
    entry: ArabicPatchEntry;
    gameRoot: string | null;
  } | null>(null);

  const manifestMap = new Map<string, ArabicPatchManifest>();
  for (const m of installedManifests) {
    manifestMap.set(m.patchKey, m);
  }

  const findInstalledGame = (entry: ArabicPatchEntry): GameEntry | null => {
    if (entry.steamAppId) {
      const byId = games.find((g) => g.steamAppId === entry.steamAppId);
      if (byId) return byId;
    }
    const target = normalizeName(entry.name);
    if (!target) return null;
    return games.find((g) => normalizeName(g.name) === target) ?? null;
  };

  const catalogEntries = (catalog?.games ?? []).filter((entry) => {
    const q = query.trim().toLowerCase();
    if (!q) return true;
    return (
      entry.name.toLowerCase().includes(q) ||
      entry.translator.toLowerCase().includes(q)
    );
  });

  const localOnlyManifests = installedManifests.filter(
    (m) => !(catalog?.games ?? []).some((e) => e.id === m.patchKey)
  );

  return (
    <div className="flex-1 overflow-y-auto">
      <div className="max-w-[1360px] mx-auto px-8 py-7 space-y-7 flex flex-col min-h-full">
        {/* Page Header */}
        <div className="flex items-end justify-between gap-4 flex-wrap">
          <div className="space-y-1 max-w-2xl">
            <h1 className="text-[26px] font-medium leading-[1.3] text-[#ededed]">
              {t.arabicPageTitle}
            </h1>
            <p className="text-[14px] text-[#a1a1a6] leading-[1.65]">
              {t.arabicPageSubtitle}
            </p>
          </div>

          <div className="flex items-center gap-2.5 flex-wrap">
            {(catalog?.games?.length ?? 0) > 0 && (
              <div className="relative w-56">
                <Search
                  className="w-4 h-4 text-[#7e7e85] absolute top-1/2 -translate-y-1/2 start-3 pointer-events-none"
                  strokeWidth={1.6}
                />
                <input
                  type="text"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder={t.arabicSearchPlaceholder}
                  className="w-full h-9 ps-9 pe-3 rounded-lg bg-[#1a1a1c] border border-white/[0.08] text-[14px] text-[#ededed] placeholder:text-[#7e7e85] focus:border-white/25 focus:outline-none"
                />
              </div>
            )}

            <button
              type="button"
              disabled={busyPatchKey !== null}
              onClick={onInstallLocalPatch}
              className="h-9 px-3.5 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.1] text-[13px] font-medium text-[#ededed] flex items-center gap-2 transition-colors cursor-pointer disabled:opacity-50"
            >
              <FolderPlus className="w-4 h-4 text-[#a1a1a6]" strokeWidth={1.6} />
              <span>{t.arabicInstallLocal}</span>
            </button>

            <button
              type="button"
              disabled={loading}
              onClick={onRefresh}
              title={t.arabicRefresh}
              aria-label={t.arabicRefresh}
              className="h-9 w-9 rounded-lg bg-[#1a1a1c] hover:bg-[#222225] border border-white/[0.08] text-[#a1a1a6] hover:text-[#ededed] flex items-center justify-center transition-colors cursor-pointer disabled:opacity-50"
            >
              <RefreshCw
                className={`w-4 h-4 ${loading ? "animate-spin" : ""}`}
                strokeWidth={1.6}
              />
            </button>
          </div>
        </div>

        {/* Main Content */}
        <div className="flex-1 space-y-8">
          {loading && !catalog ? (
            <div className="py-16 text-[14px] text-[#a1a1a6]">...</div>
          ) : catalogEntries.length === 0 ? (
            <div className="py-20 text-center space-y-3 max-w-lg mx-auto">
              <h2 className="text-[19px] font-medium text-[#ededed]">
                {t.arabicEmptyTitle}
              </h2>
              <p className="text-[14px] text-[#a1a1a6] leading-[1.75]">
                {t.arabicEmptyDesc}
              </p>
            </div>
          ) : (
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-5">
              {catalogEntries.map((entry) => {
                const matchedGame = findInstalledGame(entry);
                const installed = manifestMap.get(entry.id);
                const isInstaller = isInstallerEntry(entry);
                const isBusy = busyPatchKey === entry.id;
                const coverSrc =
                  entry.coverUrl ||
                  (entry.steamAppId
                    ? `https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/${entry.steamAppId}/header.jpg`
                    : null);

                return (
                  <div
                    key={entry.id}
                    className="rounded-xl overflow-hidden bg-[#1a1a1c] border border-white/[0.08] flex flex-col"
                  >
                    {/* Wide rectangular cover */}
                    <div className="relative aspect-[460/215] w-full bg-[#111113] overflow-hidden">
                      {coverSrc ? (
                        <img
                          src={coverSrc}
                          alt={entry.name}
                          className="w-full h-full object-cover"
                        />
                      ) : (
                        <div className="w-full h-full p-5 flex items-end bg-[#18181b]">
                          <span className="text-[19px] font-medium text-[#ededed]/80 line-clamp-2">
                            <bdi>{entry.name}</bdi>
                          </span>
                        </div>
                      )}
                      <div className="absolute inset-x-0 bottom-0 h-16 bg-gradient-to-t from-[#141415]/90 to-transparent pointer-events-none" />

                      {isInstaller && (
                        <span className="absolute top-2.5 start-2.5 px-2.5 py-0.5 rounded-md bg-[#141415]/85 border border-[#e0a346]/45 text-[11px] font-medium text-[#f3ca82]">
                          {t.arabicInstallerBadge}
                        </span>
                      )}

                      {installed ? (
                        <span className="absolute top-2.5 end-2.5 px-2.5 py-0.5 rounded-md bg-[#141415]/85 border border-[#4cc38a]/45 text-[12px] font-medium text-[#7ee0b0]">
                          {t.arabicInstalledBadge}
                        </span>
                      ) : matchedGame ? (
                        <span className="absolute top-2.5 end-2.5 px-2.5 py-0.5 rounded-md bg-[#141415]/85 border border-white/[0.15] text-[12px] font-medium text-[#ededed]">
                          {t.arabicDetectedOnPc}
                        </span>
                      ) : null}
                    </div>

                    {/* Card body */}
                    <div className="p-4 flex-1 flex flex-col justify-between gap-4">
                      <div className="space-y-1.5">
                        <div className="flex items-center justify-between gap-2">
                          <h3 className="text-[16px] font-medium text-[#ededed] truncate">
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
                          {entry.translator && (
                            <span>
                              {t.arabicTranslatorPrefix} {entry.translator}
                            </span>
                          )}
                          {entry.sourceUrl && (
                            <>
                              <span className="text-white/15">•</span>
                              <button
                                type="button"
                                onClick={() => onOpenExternal(entry.sourceUrl!)}
                                className="inline-flex items-center gap-1 text-[#a1a1a6] hover:text-[#ededed] underline underline-offset-2 cursor-pointer"
                              >
                                <span>{t.arabicSourceLink}</span>
                                <ExternalLink className="w-3 h-3" />
                              </button>
                            </>
                          )}
                        </div>

                        {entry.notes && (
                          <p className="text-[13px] text-[#7e7e85] leading-[1.6]">
                            {entry.notes}
                          </p>
                        )}
                      </div>

                      <div className="flex items-center gap-2">
                        {isInstaller ? (
                          <button
                            type="button"
                            disabled={busyPatchKey !== null}
                            onClick={() =>
                              setPendingInstaller({
                                entry,
                                gameRoot: matchedGame ? matchedGame.rootDir : null,
                              })
                            }
                            className="w-full h-9 px-3 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] border border-[#e0a346]/40 disabled:opacity-45 text-[#f3ca82] text-[13px] font-medium inline-flex items-center justify-center gap-2 transition-colors cursor-pointer"
                          >
                            <ShieldCheck className="w-4 h-4 shrink-0" strokeWidth={1.7} />
                            <span>
                              {isBusy
                                ? t.arabicRunningInstaller
                                : t.arabicRunInstallerAction}
                            </span>
                          </button>
                        ) : installed ? (
                          <button
                            type="button"
                            disabled={busyPatchKey !== null}
                            onClick={() => onUninstallPatch(entry.id)}
                            className="w-full h-9 px-3 rounded-lg bg-transparent hover:bg-[#e5484d]/12 border border-[#e5484d]/35 text-[13px] font-medium text-[#f29ca0] transition-colors cursor-pointer disabled:opacity-45"
                          >
                            {isBusy ? t.arabicRemoving : t.arabicRemoveAction}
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
                            className="w-full h-9 px-3 rounded-lg bg-[#76b900] hover:bg-[#85cf00] disabled:opacity-45 text-[#0c1106] text-[13px] font-semibold transition-colors cursor-pointer"
                          >
                            {isBusy
                              ? t.arabicInstalling
                              : matchedGame
                                ? t.arabicInstallAction
                                : t.arabicPickFolderAndInstall}
                          </button>
                        )}
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          )}

          {/* Locally installed patches (if user installed custom .pak/.zip) */}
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
                      className="h-8 px-3 rounded-lg hover:bg-[#e5484d]/15 border border-[#e5484d]/30 text-[12px] font-medium text-[#f29ca0] flex items-center gap-1.5 shrink-0 cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" strokeWidth={1.6} />
                      <span>{t.arabicRemoveAction}</span>
                    </button>
                  </div>
                ))}
              </div>
            </section>
          )}
        </div>

        {/* Always-visible calm footer notice about ongoing game additions */}
        <footer className="pt-5 border-t border-white/[0.08] flex items-center justify-between gap-4 flex-wrap text-[13px] text-[#a1a1a6]">
          <p className="leading-[1.65]">{t.arabicFooterNotice}</p>
          {catalog?.updatedAt && (
            <bdi dir="ltr" className="font-mono-data text-[12px] text-[#7e7e85]">
              {catalog.updatedAt}
            </bdi>
          )}
        </footer>
      </div>

      {/* Security Confirmation Modal for External (.exe) Installers */}
      {pendingInstaller && (
        <div
          className="fixed inset-0 z-50 bg-black/70 backdrop-blur-[2px] flex items-center justify-center p-4"
          onClick={() => setPendingInstaller(null)}
        >
          <div
            className="w-full max-w-lg rounded-xl bg-[#1a1a1c] border border-white/[0.1] p-6 space-y-5 shadow-2xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-start justify-between gap-4">
              <div className="flex items-center gap-2.5">
                <ShieldCheck className="w-5 h-5 text-[#f3ca82] shrink-0" strokeWidth={1.7} />
                <h2 className="text-[17px] font-semibold text-[#ededed]">
                  {t.arabicInstallerModalTitle}
                </h2>
              </div>
              <button
                type="button"
                onClick={() => setPendingInstaller(null)}
                className="text-[#7e7e85] hover:text-[#ededed] cursor-pointer"
                aria-label={t.close}
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <p className="text-[13.5px] text-[#a1a1a6] leading-[1.7]">
              {t.arabicInstallerModalDesc}
            </p>

            <div className="rounded-lg bg-[#141415] border border-white/[0.08] p-3.5 space-y-2 text-[13px]">
              <div className="flex items-center justify-between gap-3">
                <span className="text-[#ededed] font-medium">
                  <bdi>{pendingInstaller.entry.name}</bdi>
                </span>
                {pendingInstaller.entry.version && (
                  <bdi dir="ltr" className="font-mono-data text-[12px] text-[#7e7e85]">
                    v{pendingInstaller.entry.version}
                  </bdi>
                )}
              </div>

              <div className="flex items-center gap-2 text-[#a1a1a6] flex-wrap">
                {pendingInstaller.entry.translator && (
                  <span>
                    {t.arabicTranslatorPrefix} {pendingInstaller.entry.translator}
                  </span>
                )}
                {pendingInstaller.entry.sourceUrl && (
                  <>
                    <span className="text-white/15">•</span>
                    <button
                      type="button"
                      onClick={() => onOpenExternal(pendingInstaller.entry.sourceUrl!)}
                      className="inline-flex items-center gap-1 text-[#ededed] underline underline-offset-2 cursor-pointer"
                    >
                      <span>{t.arabicSourceLink}</span>
                      <ExternalLink className="w-3 h-3" />
                    </button>
                  </>
                )}
              </div>

              {pendingInstaller.entry.sha256 && (
                <div className="pt-1.5 border-t border-white/[0.06] space-y-1">
                  <div className="text-[11.5px] text-[#7e7e85]">
                    {t.arabicInstallerHashLabel}
                  </div>
                  <bdi
                    dir="ltr"
                    className="block font-mono-data text-[11px] text-[#a1a1a6] break-all select-all"
                  >
                    {pendingInstaller.entry.sha256}
                  </bdi>
                </div>
              )}
            </div>

            <p className="text-[12.5px] text-[#f3ca82]/90 leading-[1.65]">
              {t.arabicInstallerSafetyNote}
            </p>

            <div className="flex items-center justify-end gap-2.5 pt-1">
              <button
                type="button"
                onClick={() => setPendingInstaller(null)}
                className="h-9 px-4 rounded-lg bg-transparent hover:bg-white/[0.05] border border-white/[0.1] text-[13px] font-medium text-[#a1a1a6] hover:text-[#ededed] cursor-pointer"
              >
                {t.arabicInstallerCancelBtn}
              </button>
              <button
                type="button"
                onClick={() => {
                  const payload = pendingInstaller;
                  setPendingInstaller(null);
                  onRunInstaller(payload.entry, payload.gameRoot);
                }}
                className="h-9 px-4 rounded-lg bg-[#76b900] hover:bg-[#85cf00] text-[#0c1106] text-[13px] font-semibold cursor-pointer"
              >
                {t.arabicInstallerConfirmBtn}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
