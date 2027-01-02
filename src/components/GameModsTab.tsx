import {
  AlertTriangle,
  CheckCircle2,
  Download,
  ExternalLink,
  FolderOpen,
  Play,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import type { Dictionary, Lang } from "../i18n";
import type {
  DownloadProgressEvent,
  GameModStatus,
  ModArchiveInspection,
  ModPrerequisiteStatus,
} from "../types";
import { DownloadProgressBar } from "./DownloadProgressBar";

interface GameModsTabProps {
  t: Dictionary;
  lang: Lang;
  status: GameModStatus | null;
  busyOp: string | null;
  downloadProgress?: DownloadProgressEvent | null;
  pendingInspection?: ModArchiveInspection | null;
  onOpenNexus: (url: string) => void;
  onPickAndInstallMod: () => void;
  onInstallPrerequisite: (prerequisiteId: string) => void;
  onLaunchTool: (toolPath: string) => void;
  onConfirmPendingInstall: (filePath: string) => void;
  onDismissPendingInspection: () => void;
  onUninstallMod: (modId: string) => void;
  onOpenFolder: () => void;
}

function getSourceBadgeLabel(req: ModPrerequisiteStatus, t: Dictionary): string {
  if (req.autoInstallable || req.sourceKind === "github") {
    return t.modsSourceGitHubBadge;
  }
  if (req.sourceKind === "nexus") {
    return t.modsSourceNexusBadge;
  }
  return t.modsSourceOfficialBadge;
}

export function GameModsTab({
  t,
  lang,
  status,
  busyOp,
  downloadProgress = null,
  pendingInspection = null,
  onOpenNexus,
  onPickAndInstallMod,
  onInstallPrerequisite,
  onLaunchTool,
  onConfirmPendingInstall,
  onDismissPendingInspection,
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

  const inspectFormat = pendingInspection
    ? lang === "ar"
      ? pendingInspection.modFormatLabelAr
      : pendingInspection.modFormatLabelEn
    : "";
  const inspectWarning = pendingInspection
    ? lang === "ar"
      ? pendingInspection.warningAr
      : pendingInspection.warningEn
    : null;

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

        {/* Smart Pre-Install Mod Requirement Check Panel */}
        {pendingInspection && (
          <section
            className={`p-4 rounded-xl border space-y-3.5 ${
              !pendingInspection.canInstallDirectly
                ? "bg-[#e5484d]/10 border-[#e5484d]/35"
                : pendingInspection.missingPrerequisites.length > 0
                  ? "bg-[#e0a346]/10 border-[#e0a346]/35"
                  : "bg-[#4cc38a]/10 border-[#4cc38a]/35"
            }`}
          >
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-start gap-2.5 min-w-0">
                {pendingInspection.canInstallDirectly &&
                pendingInspection.missingPrerequisites.length === 0 ? (
                  <CheckCircle2
                    className="w-5 h-5 text-[#7ee0b0] shrink-0 mt-0.5"
                    strokeWidth={1.8}
                  />
                ) : (
                  <AlertTriangle
                    className={`w-5 h-5 shrink-0 mt-0.5 ${
                      !pendingInspection.canInstallDirectly
                        ? "text-[#f29ca0]"
                        : "text-[#f3ca82]"
                    }`}
                    strokeWidth={1.8}
                  />
                )}
                <div className="space-y-1 min-w-0">
                  <div className="text-[14px] font-semibold text-[#ededed]">
                    {!pendingInspection.canInstallDirectly
                      ? t.modsInspectBlockedTitle
                      : t.modsInspectHeading}
                  </div>
                  <div className="flex items-center gap-2 flex-wrap text-[12px]">
                    <bdi className="font-medium text-[#ededed]">
                      {pendingInspection.displayName}
                    </bdi>
                    <span className="text-white/25">•</span>
                    <span className="text-[#a1a1a6]">
                      {t.modsInspectFormatLabel}:
                    </span>
                    <span className="px-2 py-0.5 rounded-md bg-white/[0.08] text-[#ededed] font-medium">
                      {inspectFormat}
                    </span>
                  </div>
                </div>
              </div>

              <button
                type="button"
                onClick={onDismissPendingInspection}
                className="p-1 rounded-md text-[#a1a1a6] hover:text-[#ededed] hover:bg-white/[0.08] transition-colors cursor-pointer shrink-0"
                aria-label={t.modsInspectCancel}
              >
                <X className="w-4 h-4" strokeWidth={1.8} />
              </button>
            </div>

            {inspectWarning && (
              <p className="text-[13px] text-[#ededed]/85 leading-[1.65]">
                {inspectWarning}
              </p>
            )}

            {pendingInspection.canInstallDirectly &&
            pendingInspection.missingPrerequisites.length > 0 ? (
              <div className="space-y-2.5">
                <p className="text-[13px] text-[#f3ca82] leading-[1.6]">
                  {t.modsInspectMissingDesc}
                </p>

                <div className="divide-y divide-white/[0.08] rounded-lg bg-[#141415]/70 border border-white/[0.08] px-3.5">
                  {pendingInspection.missingPrerequisites.map((req) => {
                    const useCase =
                      lang === "ar" ? req.useCaseAr : req.useCaseEn;
                    const dropHint =
                      lang === "ar" ? req.dropHintAr : req.dropHintEn;
                    const isInstallingThis = busyOp === `prereq:${req.id}`;
                    return (
                      <div
                        key={req.id}
                        className="py-3 flex items-center justify-between gap-3 flex-wrap"
                      >
                        <div className="space-y-0.5 min-w-0 flex-1">
                          <div className="flex items-center gap-2 flex-wrap">
                            <bdi
                              dir="ltr"
                              className="text-[14px] font-medium text-[#ededed]"
                            >
                              {req.name}
                            </bdi>
                            <span className="px-2 py-0.5 rounded-md bg-white/[0.06] border border-white/[0.1] text-[11px] text-[#a1a1a6]">
                              {getSourceBadgeLabel(req, t)}
                            </span>
                          </div>
                          {useCase && (
                            <p className="text-[12px] text-[#a1a1a6] leading-[1.55]">
                              {useCase}
                            </p>
                          )}
                          {!req.autoInstallable && dropHint && (
                            <p className="text-[12px] text-[#7e7e85] leading-[1.55]">
                              {dropHint}
                            </p>
                          )}
                        </div>

                        <div className="shrink-0">
                          {req.autoInstallable ? (
                            <button
                              type="button"
                              disabled={busyOp !== null}
                              onClick={() => onInstallPrerequisite(req.id)}
                              className="h-8 px-3 rounded-lg bg-[#76b900] hover:bg-[#85cf00] disabled:opacity-45 text-[#0c1106] text-[12px] font-semibold flex items-center gap-1.5 transition-colors cursor-pointer"
                            >
                              <Download
                                className="w-3.5 h-3.5"
                                strokeWidth={2}
                              />
                              <span>
                                {isInstallingThis
                                  ? t.modsPrereqsInstalling
                                  : t.modsPrereqsAutoInstall}
                              </span>
                            </button>
                          ) : (
                            <button
                              type="button"
                              onClick={() => onOpenNexus(req.officialUrl)}
                              className="h-8 px-3 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] border border-white/[0.12] text-[12px] font-medium text-[#ededed] flex items-center gap-1.5 transition-colors cursor-pointer"
                            >
                              <ExternalLink
                                className="w-3.5 h-3.5"
                                strokeWidth={1.75}
                              />
                              <span>{t.modsPrereqsDownloadOfficial}</span>
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>

                <div className="flex items-center gap-2.5 pt-1 flex-wrap">
                  <button
                    type="button"
                    disabled={busyOp !== null}
                    onClick={() =>
                      onConfirmPendingInstall(pendingInspection.filePath)
                    }
                    className="h-8 px-3.5 rounded-lg bg-[#222225] hover:bg-[#2a2a2e] disabled:opacity-45 border border-white/[0.12] text-[12px] font-medium text-[#ededed] transition-colors cursor-pointer"
                  >
                    {t.modsInspectInstallAnyway}
                  </button>
                  <button
                    type="button"
                    onClick={onDismissPendingInspection}
                    className="h-8 px-3 rounded-lg text-[12px] text-[#a1a1a6] hover:text-[#ededed] transition-colors cursor-pointer"
                  >
                    {t.modsInspectCancel}
                  </button>
                </div>
              </div>
            ) : pendingInspection.canInstallDirectly ? (
              <div className="flex items-center justify-between gap-3 flex-wrap pt-1">
                <p className="text-[13px] text-[#7ee0b0] leading-[1.6]">
                  {t.modsInspectReadyToInstall}
                </p>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    disabled={busyOp !== null}
                    onClick={() =>
                      onConfirmPendingInstall(pendingInspection.filePath)
                    }
                    className="h-9 px-4 rounded-lg bg-[#76b900] hover:bg-[#85cf00] disabled:opacity-45 text-[#0c1106] text-[13px] font-semibold transition-colors cursor-pointer"
                  >
                    {t.modsInspectInstallNow}
                  </button>
                  <button
                    type="button"
                    onClick={onDismissPendingInspection}
                    className="h-9 px-3 rounded-lg text-[12px] text-[#a1a1a6] hover:text-[#ededed] transition-colors cursor-pointer"
                  >
                    {t.modsInspectCancel}
                  </button>
                </div>
              </div>
            ) : null}
          </section>
        )}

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
                const useCase =
                  lang === "ar" ? req.useCaseAr : req.useCaseEn;
                const dropHint =
                  lang === "ar" ? req.dropHintAr : req.dropHintEn;
                const isInstallingThis = busyOp === `prereq:${req.id}`;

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
                        <span className="px-2 py-0.5 rounded-md bg-white/[0.05] border border-white/[0.09] text-[11px] font-medium text-[#a1a1a6]">
                          {getSourceBadgeLabel(req, t)}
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
                      {!req.installed && dropHint && (
                        <p className="text-[12px] text-[#7e7e85] leading-[1.6]">
                          {dropHint}
                        </p>
                      )}
                      {isInstallingThis && downloadProgress && (
                        <div className="pt-1 max-w-sm">
                          <DownloadProgressBar
                            t={t}
                            progress={downloadProgress}
                            compact
                          />
                        </div>
                      )}
                    </div>

                    <div className="shrink-0 flex items-center gap-2">
                      {req.installed && req.launchPath ? (
                        <button
                          type="button"
                          disabled={busyOp !== null}
                          onClick={() => onLaunchTool(req.launchPath!)}
                          className="h-9 px-3.5 rounded-lg bg-[#ededed] hover:bg-white disabled:opacity-45 text-[#141415] text-[13px] font-semibold flex items-center gap-1.5 transition-colors cursor-pointer"
                        >
                          <Play className="w-3.5 h-3.5" strokeWidth={2} />
                          <span>{t.modsLaunchToolAction}</span>
                        </button>
                      ) : !req.installed && req.autoInstallable ? (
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
