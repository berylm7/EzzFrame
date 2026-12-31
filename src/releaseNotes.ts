export interface ReleaseNoteItem {
  titleAr: string;
  detailAr: string;
  titleEn: string;
  detailEn: string;
}

export interface ReleaseNoteEntry {
  version: string;
  items: ReleaseNoteItem[];
}

/**
 * Add a new entry at the TOP of this list whenever you bump the app version.
 * The "What's New" modal automatically displays the matching version once after updating.
 */
export const RELEASE_NOTES: ReleaseNoteEntry[] = [
  {
    version: "1.5.9",
    items: [
      {
        titleAr: "قاعدة بيانات ذكية شاملة لأدوات ومحرّكات المودات",
        detailAr:
          "يتعرف التطبيق الآن تلقائياً على أكثر من 45 أداة ومشغّل مودات (مثل Fluffy Mod Manager و REFramework و UE4SS و BepInEx و Mod Engine 2 وغيرها) مع توضيح أي مود يحتاج أي أداة ومزامنة تلقائية لقاعدة البيانات أونلاين",
        titleEn: "Universal Mod Engine Database with auto-sync",
        detailEn:
          "Recognizes 45+ mod engines and loaders (Fluffy Mod Manager, REFramework, UE4SS, BepInEx, Mod Engine 2, etc.), clearly explains which mods need which tool, and auto-syncs definitions online",
      },
      {
        titleAr: "فحص ذكي للمودات قبل التثبيت",
        detailAr:
          "يفحص EzzFrame محتوى أرشيف المود تلقائياً (modinfo.ini، natives/، .lua، .xl، .pak، .asi، SKSE/F4SE/SFSE وغيرها) ويخبرك فوراً بالأداة الناقصة مع زر تثبيت تلقائي من GitHub أو الرابط الرسمي لـ Nexus Mods",
        titleEn: "Smart pre-install mod inspection",
        detailEn:
          "Inspects mod archives before installation (modinfo.ini, natives/, .lua, .xl, .pak, .asi, SKSE/F4SE/SFSE, etc.) and surfaces missing tools with 1-click GitHub install or official Nexus links",
      },
      {
        titleAr: "دعم كامل لـ Fluffy Mod Manager وألعاب RE Engine (ومنها RE3)",
        detailAr:
          "اسحب أرشيف Fluffy Mod Manager مرة واحدة ليُثبّت كأداة مشتركة لجميع ألعاب RE Engine و Capcom و PlayStation PC، مع زر «تشغيل الأداة» مباشرة وتوجيه مودات الملابس والشخصيات تلقائياً إلى Games/<Game>/Mods/",
        titleEn: "Full Fluffy Mod Manager & RE Engine support",
        detailEn:
          "Drop Fluffy Mod Manager once to share it across all RE Engine, Capcom & PlayStation PC titles with direct Launch support and automatic routing into Games/<Game>/Mods/",
      },
      {
        titleAr: "التعرف التلقائي عند سحب أدوات المودات وتشغيلها من التطبيق",
        detailAr:
          "إضافة دعم Street Fighter 6 وترقية Sleeping Dogs ModLoader للتحميل التلقائي من GitHub، مع التعرف الآمن على أدوات المودات عند سحبها وإظهار زر تشغيل مباشر للأدوات المستقلة",
        titleEn: "Auto-recognition & direct launch for mod tools",
        detailEn:
          "Added Street Fighter 6 support, upgraded Sleeping Dogs ModLoader to 1-click GitHub install, safely recognizes dropped mod managers, and adds a direct Launch button for installed tools",
      },
    ],
  },
  {
    version: "1.5.8",
    items: [
      {
        titleAr: "إصلاح عاجل لاتصال HTTPS وتحديثات التطبيق",
        detailAr:
          "ربط محرك شهادات الويندوز (native-tls) صراحةً مع ureq لإصلاح فشل التحميل والتحديث التلقائي الذي ظهر في 1.5.6 و 1.5.7",
        titleEn: "Critical HTTPS and auto-update fix",
        detailEn:
          "Explicitly attached the Windows native-tls connector to ureq, fixing HTTPS downloads and update checks broken in 1.5.6 and 1.5.7",
      },
      {
        titleAr: "شريط تحميل مباشر مع سرعة الإنترنت",
        detailAr:
          "يعرض النسبة المئوية والحجم المحمّل والسرعة اللحظية في Frame Gen و DLSS Swapper و OptiScaler و RTX 40 MFG",
        titleEn: "Live download progress and speed",
        detailEn:
          "Shows percentage, downloaded size, and real-time speed across Frame Gen, DLSS Swapper, OptiScaler, and RTX 40 MFG",
      },
      {
        titleAr: "استقرار أفضل للاتصال بالشبكة",
        detailAr:
          "دعم شهادات الويندوز لحل تعارض برامج الحماية مثل Kaspersky و ESET مع قراءة إعدادات Proxy الويندوز تلقائياً",
        titleEn: "More reliable networking",
        detailEn:
          "Uses Windows native TLS certificates to avoid antivirus HTTPS conflicts and detects Windows System Proxy automatically",
      },
      {
        titleAr: "إصلاح تعليق زر «جاري التفعيل»",
        detailAr:
          "منع تشغيل تنزيلين لحزمة المحرك بالتوازي مع إعادة محاولة تلقائية حتى 3 مرات عند تقطيع الإنترنت",
        titleEn: "Fixed stuck activation state",
        detailEn:
          "Serializes concurrent engine downloads and retries automatically up to 3 times on unstable connections",
      },
      {
        titleAr: "إصلاح أخطاء DLSS Swapper",
        detailAr:
          "حذف الكاش التالف تلقائياً، إضافة User-Agent سليم لتجنب رفض السيرفر، وتجاوز ملفات DLL المقيدة للقراءة فقط",
        titleEn: "DLSS Swapper reliability fixes",
        detailEn:
          "Automatically purges corrupt cached archives, sends a proper User-Agent header, and clears Read-Only DLL flags",
      },
    ],
  },
];

export function getReleaseNotesForVersion(appVersion: string): ReleaseNoteEntry {
  const clean = appVersion.trim().replace(/^v/i, "");
  return (
    RELEASE_NOTES.find((r) => r.version.toLowerCase() === clean.toLowerCase()) ??
    RELEASE_NOTES[0]
  );
}
