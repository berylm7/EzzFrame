import {
  CheckCircle2,
  Download,
  ExternalLink,
  FolderOpen,
  Trash2,
  Upload,
} from "lucide-react";
import type { Dictionary, Lang } from "../i18n";
import type { GameModStatus } from "../types";

interface GameModsTabProps {
  t: Dictionary;
  lang: Lang;
  status: GameModStatus | null;
  busyOp: string | null;
  onOpenNexus: (url: string) => void;
  onPickAndInstallMod: () => void;
  onInstallPrerequisite: (prerequisiteId: string) => void;
  onUninstallMod: (modId: string) => void;
  onOpenFolder: () => void;
}

export function GameModsTab({
  t,
  lang,
  status,
  busyOp,
  onOpenNexus,
  onPickAndInstallMod,
  onInstallPrerequisite,
  onUninstallMod,
  onOpenFolder,
}: GameModsTabProps) {
  if (!status) {
    return <div className="py-10 text-[14px] text-[#a1a1a6]">...</div>;
  }

  const onlineWarning =
    lang === "ar" ? status.onlineWarningAr : status.onlineWarningEn;
  const guideNote = lang === "ar" ? status.guideNoteAr : status.guideNoteEn;
  const nexusButtonLabel = status.nexusDirectMatch
    ? t.modsOpenNexusDirect
    : t.modsOpenNexusSearch;

  return (
    <div className="grid grid-cols-1 lg:grid-cols-[1fr_290px] gap-8 items-start">
      {/* Main Column */}
      <div className="space-y-8 min-w-0">
        {/* Header & Game-Specific Guide */}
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

        {/* Core Prerequisites / Frameworks */}
        <section className="space-y-3">
          <h3 className="text-[14px] font-medium text-[#a1a1a6]">
            {t.modsPrereqsHeading}
          </h3>
          {status.prerequisites.length === 0 ? (
            <div className="border-y border-white/[0.08] py-4 space-y-1">
              <div className="flex items-center gap-2.5 flex-wrap">
                <span className="text-[15px] font-medium text-[#ededed]">
                  {t.modsNoPrereqTitle}
                </span>
                <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md bg-[#4cc38a]/12 border border-[#4cc38a]/30 text-[12px] font-medium text-[#7ee0b0]">
                  <CheckCircle2 className="w-3.5 h-3.5" strokeWidth={1.75} />
                  <span>{t.modsPrereqsReadyBadge}</span>
                </span>
              </div>
              <p className="text-[13px] text-[#a1a1a6] leading-[1.6]">
                {t.modsNoPrereqDesc}
              </p>
            </div>
          ) : (
            <div className="divide-y divide-white/[0.08] border-y border-white/[0.08]">
              {status.prerequisites.map((req) => {
                const desc =
                  lang === "ar" ? req.descriptionAr : req.descriptionEn;
                const dropHint =
                  lang === "ar" ? req.dropHintAr : req.dropHintEn;
                const isInstallingThis = busyOp === `prereq:${req.id}`;

                return (
                  <div
                    key={req.id}
                    className="py-4 flex items-start justify-between gap-4 flex-wrap"
                  >
                    <div className="space-y-1 min-w-0 flex-1">
                      <div className="flex items-center gap-2.5 flex-wrap">
                        <bdi
                          dir="ltr"
                          className="text-[15px] font-medium text-[#ededed]"
                        >
                          {req.name}
                        </bdi>
                        {req.version && (
                          <bdi
                            dir="ltr"
                            className="font-mono-data text-[12px] text-[#7e7e85]"
                          >
                            v{req.version}
                          </bdi>
                        )}
                        {req.installed ? (
                          <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md bg-[#4cc38a]/12 border border-[#4cc38a]/30 text-[12px] font-medium text-[#7ee0b0]">
                            <CheckCircle2
                              className="w-3.5 h-3.5"
                              strokeWidth={1.75}
                            />
                            <span>{t.modsPrereqsReadyBadge}</span>
                          </span>
                        ) : (
                          <span className="px-2 py-0.5 rounded-md bg-[#e0a346]/12 border border-[#e0a346]/30 text-[12px] font-medium text-[#f3ca82]">
                            {t.modsPrereqsMissingBadge}
                          </span>
                        )}
                      </div>
                      <p className="text-[13px] text-[#a1a1a6] leading-[1.6]">
                        {desc}
                      </p>
                      {!req.installed && dropHint && (
                        <p className="text-[12px] text-[#7e7e85] leading-[1.6]">
                          {dropHint}
                        </p>
                      )}
                    </div>

                    <div className="shrink-0 flex items-center gap-2">
                      {!req.installed && req.autoInstallable ? (
                        <button
                          type="button"
                          disabled={busyOp !== null}
                          onClick={() => onInstallPrerequisite(req.id)}
                          className="h-9 px-3.5 rounded-lg bg-[#76b900] hover:bg-[#85cf00] disabled:opacity-45 text-[#0c1106] text-[13px] font-semibold flex items-center gap-1.5 transition-colors cursor-pointer"
                        >
                          <Download className="w-3.5 h-3.5" strokeWidth={2} />
                          <span>
                            {isInstallingThis
                              ? t.modsPrereqsInstalling
                              : t.modsPrereqsAutoInstall}
                          </span>
                        </button>
                      ) : !req.installed ? (
                        <button
                          type="button"
                          onClick={() => onOpenNexus(req.officialUrl)}
                          className="h-9 px-3.5 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.1] text-[13px] font-medium text-[#ededed] flex items-center gap-1.5 transition-colors cursor-pointer"
                        >
                          <ExternalLink
                            className="w-3.5 h-3.5"
                            strokeWidth={1.75}
                          />
                          <span>{t.modsPrereqsDownloadOfficial}</span>
                        </button>
                      ) : null}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        {/* Installed Mods List */}
        <section className="space-y-3">
          <h3 className="text-[14px] font-medium text-[#a1a1a6]">
            {t.modsInstalledHeading}
          </h3>

          {status.installedMods.length === 0 ? (
            <div className="p-6 rounded-xl bg-[#1a1a1c] border border-dashed border-white/[0.12] text-center space-y-2">
              <p className="text-[14px] text-[#a1a1a6] leading-[1.7]">
                {t.modsEmptyInstalled}
              </p>
            </div>
          ) : (
            <div className="divide-y divide-white/[0.08] border-y border-white/[0.08]">
              {status.installedMods.map((modItem) => {
                const isRemovingThis = busyOp === `remove:${modItem.modId}`;
                return (
                  <div
                    key={modItem.modId}
                    className="py-3.5 flex items-center justify-between gap-4 flex-wrap"
                  >
                    <div className="space-y-1 min-w-0 flex-1">
                      <div className="flex items-center gap-2 flex-wrap">
                        <bdi className="text-[15px] font-medium text-[#ededed] truncate">
                          {modItem.name}
                        </bdi>
                        <bdi
                          dir="ltr"
                          className="font-mono-data text-[11px] px-2 py-0.5 rounded-md bg-white/[0.06] text-[#a1a1a6]"
                        >
                          {modItem.routeLabel}
                        </bdi>
                      </div>
                      <div className="flex items-center gap-2 text-[12px] text-[#7e7e85] flex-wrap">
                        <bdi dir="ltr" className="font-mono-data">
                          {modItem.sourceFilename}
                        </bdi>
                        <span>•</span>
                        <span className="tabular-nums">
                          {modItem.installedFiles.length} {t.modsFilesCount}
                        </span>
                      </div>
                    </div>

                    <button
                      type="button"
                      disabled={busyOp !== null}
                      onClick={() => onUninstallMod(modItem.modId)}
                      className="h-8 px-3 rounded-lg bg-transparent hover:bg-[#e5484d]/15 disabled:opacity-45 border border-[#e5484d]/35 text-[13px] font-medium text-[#f29ca0] flex items-center gap-1.5 transition-colors cursor-pointer shrink-0"
                    >
                      <Trash2 className="w-3.5 h-3.5" strokeWidth={1.6} />
                      <span>
                        {isRemovingThis ? t.modsRemoving : t.modsRemoveAction}
                      </span>
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        <p className="text-[12px] text-[#7e7e85] pt-2 border-t border-white/[0.08] leading-[1.65]">
          {t.modsSafetyFooter}
        </p>
      </div>

      {/* Side Action & Summary Rail */}
      <aside className="rounded-xl bg-[#1a1a1c] border border-white/[0.08] p-5 space-y-5 lg:sticky lg:top-6">
        <div className="space-y-2.5">
          <button
            type="button"
            disabled={busyOp !== null}
            onClick={onPickAndInstallMod}
            className="w-full h-11 px-4 rounded-xl bg-[#76b900] hover:bg-[#85cf00] disabled:opacity-45 text-[#0c1106] font-semibold text-[14px] flex items-center justify-center gap-2 transition-colors cursor-pointer"
          >
            <Upload className="w-4 h-4 shrink-0" strokeWidth={2} />
            <span>
              {busyOp === "installFile"
                ? t.modsInstallingFile
                : t.modsInstallFileAction}
            </span>
          </button>

          <p className="text-[12px] text-[#7e7e85] text-center leading-[1.5]">
            {t.modsDropHint}
          </p>

          <button
            type="button"
            onClick={() => onOpenNexus(status.nexusUrl)}
            className="w-full h-10 px-4 rounded-xl bg-[#ededed] hover:bg-white text-[#141415] font-medium text-[13px] flex items-center justify-center gap-2 transition-colors cursor-pointer"
          >
            <ExternalLink className="w-4 h-4 shrink-0" strokeWidth={1.8} />
            <span>{nexusButtonLabel}</span>
          </button>
        </div>

        <div className="pt-4 border-t border-white/[0.08] space-y-3 text-[13px]">
          <div className="flex items-center justify-between gap-2">
            <span className="text-[#7e7e85]">{t.modsSummaryEngine}</span>
            <bdi dir="ltr" className="font-mono-data text-[#ededed]">
              {status.engineLabel}
            </bdi>
          </div>
          <div className="flex items-center justify-between gap-2">
            <span className="text-[#7e7e85]">{t.modsSummaryDestination}</span>
            <bdi
              dir="ltr"
              className="font-mono-data text-[12px] text-[#a1a1a6] text-end truncate max-w-[165px]"
              title={status.installDestinationHint}
            >
              {status.installDestinationHint}
            </bdi>
          </div>
          <div className="flex items-center justify-between gap-2">
            <span className="text-[#7e7e85]">
              {t.modsSummaryInstalledCount}
            </span>
            <span className="font-mono-data tabular-nums text-[#ededed]">
              {status.installedMods.length}
            </span>
          </div>
        </div>

        <button
          type="button"
          onClick={onOpenFolder}
          className="w-full h-9 px-3 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.08] text-[13px] font-medium text-[#ededed] flex items-center justify-center gap-2 transition-colors cursor-pointer"
        >
          <FolderOpen className="w-3.5 h-3.5" strokeWidth={1.6} />
          <span>{t.openFolder}</span>
        </button>
      </aside>
    </div>
  );
}
