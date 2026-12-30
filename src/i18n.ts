export type Lang = "ar" | "en";

export interface Dictionary {
  appName: string;
  navLibrary: string;
  navArabic: string;
  navPackages: string;
  backToLibrary: string;
  tabFrameGen: string;
  tabOptiScaler: string;
  tabDlssSwapper: string;
  systemReady: string;
  systemAttention: string;
  driver: string;
  hagsOn: string;
  hagsOff: string;
  hagsUnknown: string;
  noPackage: string;
  importZip: string;
  detectedZipBanner: string;
  importNow: string;
  scanGames: string;
  scanning: string;
  addGame: string;
  addFolder: string;
  customFolders: string;
  addScanFolder: string;
  searchGames: string;
  filterAll: string;
  filterSafe: string;
  filterInstalled: string;
  emptyLibraryTitle: string;
  emptyLibraryHint: string;
  dropOverlayTitle: string;
  dropOverlaySub: string;
  installedBadge: string;
  installedExternalBadge: string;
  notInstalledBadge: string;
  blockedBadge: string;
  upgradeAvailable: string;
  upgradeNow: string;
  antiCheatBlockedTitle: string;
  antiCheatBlockedBody: string;
  antiCheatDetectedLabel: string;
  antiCheatSafeNote: string;
  genAUpgradeNote: string;
  genAUpgradeToggle: string;
  vulkanWarning: string;
  legacyCleanupNotice: string;
  exeLabel: string;
  changeExe: string;
  openFolder: string;
  launchGame: string;
  removeGame: string;
  modeSectionTitle: string;
  presetRecommended: string;
  presetRecommendedDesc: string;
  presetMaxPerf: string;
  presetMaxPerfDesc: string;
  presetXess: string;
  presetXessDesc: string;
  multiplierLabel: string;
  gameDefault: string;
  summaryTitle: string;
  summaryProxy: string;
  summaryPackage: string;
  summaryApi: string;
  advancedSectionToggle: string;
  proxySectionTitle: string;
  proxyReasons: Record<string, string>;
  proxyImported: string;
  proxyAvailable: string;
  proxyActive: string;
  proxyConflict: string;
  proxyVulkanSkip: string;
  switchNextProxy: string;
  allowBackupForeign: string;
  dlssTierLabel: string;
  dlssTier0: string;
  dlssTier1: string;
  dlssTier2: string;
  dlssTier3: string;
  presetLabel: string;
  presetA: string;
  presetB: string;
  presetC: string;
  flowResLabel: string;
  srLabel: string;
  rrLabel: string;
  packMissingSr: string;
  packMissingRr: string;
  debugHudLabel: string;
  toggleKeyLabel: string;
  logLevelLabel: string;
  logLevel0: string;
  logLevel1: string;
  logLevel2: string;
  logLevel3: string;
  installAction: string;
  applyConfigAction: string;
  uninstallAction: string;
  checkLogAction: string;
  installing: string;
  saving: string;
  uninstalling: string;
  swapperTitle: string;
  swapperSubtitle: string;
  swapperRefreshList: string;
  swapperLoadingManifest: string;
  swapperNoDllsFound: string;
  swapperCurrentVer: string;
  swapperOriginalVer: string;
  swapperChooseVer: string;
  swapperApply: string;
  swapperSwapping: string;
  swapperRestore: string;
  swapperRestoring: string;
  swapperCached: string;
  swapperKindLabels: Record<string, string>;
  logDrawerTitle: string;
  refreshLog: string;
  close: string;
  logVerdicts: Record<string, string>;
  logIssueMessages: Record<string, string>;
  logActiveProxy: string;
  logRuntimeRedirect: string;
  logBackendStatus: string;
  logEvaluates: string;
  logNotFoundHint: string;
  enableLevel2Hint: string;
  packageModalTitle: string;
  packageActive: string;
  setActive: string;
  deletePackage: string;
  capsXefg: string;
  capsSr: string;
  capsRr: string;
  sourceLabels: Record<string, string>;
  toastInstalled: string;
  toastConfigSaved: string;
  toastUpgraded: string;
  toastProxySwitched: string;
  toastUninstalled: string;
  toastPackageImported: string;
  toastGameAdded: string;
  toastGameAddedBlocked: string;
  toastDllSwapped: string;
  toastDllRestored: string;
  engineSyncingHint: string;
  toastEngineAutoUpdated: string;
  toastEngineOfflineNeeded: string;
  supportButton: string;
  supportTitle: string;
  supportSubtitle: string;
  supportKofiAction: string;
  supportKofiHint: string;
  supportDirectTransfers: string;
  supportCopy: string;
  supportCopied: string;
  supportRedotNote: string;
  supportBinanceNote: string;
  appUpdateAvailable: string;
  appUpdateNow: string;
  appUpdating: string;
  hagsFixBanner: string;
  hagsFixButton: string;
  dlss4PresetTitle: string;
  dlss4PresetSubtitle: string;
  dlss4PresetDefault: string;
  dlss4PresetLatest: string;
  dlss4PresetK: string;
  dlss4PresetJ: string;
  dlss4PresetE: string;
  toastDlssPresetSaved: string;
  restoreAllAction: string;
  restoreAllConfirm: string;
  restoringAll: string;
  toastRestoredAll: string;
  optiUpscalerTitle: string;
  optiFsr4Title: string;
  optiFsr4Desc: string;
  optiFsr31Title: string;
  optiFsr31Desc: string;
  optiXessTitle: string;
  optiXessDesc: string;
  optiInt8Title: string;
  optiInt8Auto: string;
  optiInt8Lite: string;
  optiInt8Full: string;
  optiFgTitle: string;
  optiFgFsr: string;
  optiFgNukem: string;
  optiFgOff: string;
  optiSpoofLabel: string;
  optiWatermarkLabel: string;
  optiProxyLabel: string;
  optiInstallAction: string;
  optiInstalling: string;
  optiCredit: string;
  optiGpuNoteRdna4: string;
  optiGpuNoteRdna23: string;
  optiGpuNoteLegacy: string;
  optiGpuNoteRtx: string;
  toastOptiInstalled: string;
  toastOptiUninstalled: string;
  arabicPageTitle: string;
  arabicPageSubtitle: string;
  arabicSearchPlaceholder: string;
  arabicRefresh: string;
  arabicInstallLocal: string;
  arabicLocalSelectGame: string;
  arabicLocalPickPatch: string;
  arabicEmptyTitle: string;
  arabicEmptyDesc: string;
  arabicFooterNotice: string;
  arabicInstalledBadge: string;
  arabicDetectedOnPc: string;
  arabicInstallAction: string;
  arabicPickFolderAndInstall: string;
  arabicInstalling: string;
  arabicRemoveAction: string;
  arabicRemoving: string;
  arabicTranslatorPrefix: string;
  arabicSourceLink: string;
  arabicInstalledLocalTitle: string;
  arabicRunInstallerAction: string;
  arabicRunningInstaller: string;
  toastArabicInstalled: string;
  toastArabicInstallerLaunched: string;
  toastArabicRemoved: string;
  rtx40MfgCardTitle: string;
  rtx40MfgCardDesc: string;
  rtx40MfgProxyLabel: string;
  rtx40MfgInstallAction: string;
  rtx40MfgSwitchProxyAction: string;
  rtx40MfgInstalling: string;
  rtx40MfgUninstallAction: string;
  rtx40MfgBackspaceHint: string;
  rtx40MfgCredit: string;
  toastMfgUnlockerInstalled: string;
  toastMfgUnlockerUninstalled: string;
  rtx50MfgCardTitle: string;
  rtx50MfgCardDesc: string;
  rtx50MfgProxyHint: string;
  rtx50MfgDefault: string;
  toastMfgDriverSaved: string;
  spoofArchModeLabel: string;
  spoofArchAuto: string;
  spoofArchForceOn: string;
  spoofArchForceOff: string;
  spoofArchValueLabel: string;
  spoofArchValueAuto: string;
  spoofArchValueAda: string;
  spoofArchValueBlackwell: string;
  summarySpoofArch: string;
}

export const dict: Record<Lang, Dictionary> = {
  ar: {
    appName: "FrameShift",
    navLibrary: "مكتبة الألعاب",
    navArabic: "تعريب الألعاب",
    navPackages: "الحزم",
    backToLibrary: "العودة للمكتبة",
    tabFrameGen: "DLSS Frame Gen",
    tabOptiScaler: "FSR 4 / OptiScaler",
    tabDlssSwapper: "DLSS Swapper",
    systemReady: "جاهز",
    systemAttention: "راجع التعريف",
    driver: "التعريف",
    hagsOn: "HAGS مفعّل",
    hagsOff: "HAGS معطّل",
    hagsUnknown: "HAGS غير معروف",
    noPackage: "استيراد حزمة Frame Gen",
    importZip: "استيراد ملف ZIP",
    detectedZipBanner: "وُجدت حزمة جاهزة في التنزيلات:",
    importNow: "استيراد الآن",
    scanGames: "تحديث القائمة",
    scanning: "جاري المسح",
    addGame: "إضافة لعبة",
    addFolder: "اختيار مجلد اللعبة",
    customFolders: "مجلدات المسح",
    addScanFolder: "إضافة مجلد",
    searchGames: "بحث عن لعبة",
    filterAll: "الكل",
    filterSafe: "المتاحة للتعديل",
    filterInstalled: "المفعّلة",
    emptyLibraryTitle: "لا توجد ألعاب بعد",
    emptyLibraryHint:
      "اضغط تحديث القائمة لاكتشاف ألعابك تلقائياً، أو اسحب مجلد أي لعبة وأفلته هنا.",
    dropOverlayTitle: "أفلت المجلد أو الملف هنا",
    dropOverlaySub: "مجلد لعبة لإضافتها، أو ملف ZIP لاستيراد حزمة",
    installedBadge: "مفعّل",
    installedExternalBadge: "مفعّل يدوياً",
    notInstalledBadge: "غير مفعّل",
    blockedBadge: "أونلاين • محمي",
    upgradeAvailable: "يتوفر إصدار أحدث من حزمة Frame Gen",
    upgradeNow: "ترقية الآن",
    antiCheatBlockedTitle: "التعديل متوقف لحماية حسابك",
    antiCheatBlockedBody:
      "تستخدم هذه اللعبة نظام مكافحة غش للأونلاين. تعديل ملفات DLL فيها سواء لتوليد الإطارات أو لتبديل DLSS قد يؤدي إلى حظر دائم لحسابك، لذلك يمنع FrameShift التعديل عليها تلقائياً.",
    antiCheatDetectedLabel: "الحماية المكتشفة",
    antiCheatSafeNote:
      "استخدم FrameShift في ألعاب الطور الفردي فقط.",
    genAUpgradeNote:
      "إصدار DLSS-G في هذه اللعبة قديم، وسيتم ترقيته تلقائياً إلى 310.9.16 مع حفظ نسخة احتياطية لاستعادتها عند الإلغاء.",
    genAUpgradeToggle:
      "ترقية ملف DLSS-G تلقائياً مع حفظ نسخة احتياطية",
    vulkanWarning:
      "هذه اللعبة تعمل على Vulkan فقط؛ توليد الإطارات يدعم ألعاب DirectX 12 فقط.",
    legacyCleanupNotice:
      "توجد ملفات من إصدار قديم وسيتم تنظيفها تلقائياً عند التفعيل.",
    exeLabel: "ملف التشغيل",
    changeExe: "تغيير ملف التشغيل",
    openFolder: "فتح المجلد",
    launchGame: "تشغيل اللعبة",
    removeGame: "إزالة من القائمة",
    modeSectionTitle: "وضع التشغيل",
    presetRecommended: "متوازن (موصى به)",
    presetRecommendedDesc: "صورة مطابقة للأصلي مع سلاسة عالية",
    presetMaxPerf: "أقصى أداء",
    presetMaxPerfDesc: "أعلى معدل إطارات ممكن للألعاب الثقيلة",
    presetXess: "محرك XeSS البديل",
    presetXessDesc: "خيار بديل إذا لم يعجبك شكل DLSS",
    multiplierLabel: "مضاعف الإطارات",
    gameDefault: "تلقائي",
    summaryTitle: "ملخص الإعداد",
    summaryProxy: "ملف التوجيه",
    summaryPackage: "الحزمة النشطة",
    summaryApi: "واجهة الرسوم",
    advancedSectionToggle: "خيارات متقدمة وتشخيص",
    proxySectionTitle: "ملف التوجيه التلقائي",
    proxyReasons: {
      imported_utility: "تستورده اللعبة مباشرة دون أي تعارض",
      dynamic_utility_default: "الخيار القياسي الأكثر استقراراً",
      imported_render_path: "الخيار المتاح الوحيد بعد تجنّب التعارضات",
      fallback_render_path: "خيار احتياطي لتعارض الملفات الأخرى",
      none_available: "جميع الخيارات مستخدمة من تعديلات أخرى",
    },
    proxyImported: "مستورد باللعبة",
    proxyAvailable: "متاح",
    proxyActive: "نشط",
    proxyConflict: "مستخدم من",
    proxyVulkanSkip: "مستبعد لـ Vulkan",
    switchNextProxy: "تجربة الملف التالي",
    allowBackupForeign: "أخذ نسخة احتياطية واستبدال الملف المتعارض",
    dlssTierLabel: "مستوى التحسين",
    dlssTier0: "0 — أصلي بدون تسريع",
    dlssTier1: "1 — مطابق للأصلي",
    dlssTier2: "2 — سريع",
    dlssTier3: "3 — أسرع ما يمكن",
    presetLabel: "نمط المعالجة",
    presetA: "A — افتراضي",
    presetB: "B — فصل الواجهة",
    presetC: "C — خفيف وسريع",
    flowResLabel: "دقة التدفق البصري",
    srLabel: "تسريع DLSS Super Resolution",
    rrLabel: "تسريع Ray Reconstruction",
    packMissingSr: "غير متوفر في الحزمة الحالية",
    packMissingRr: "غير متوفر في الحزمة الحالية",
    debugHudLabel: "إظهار شريط الأداء داخل اللعبة (DebugHud)",
    toggleKeyLabel: "مفتاح المقارنة الفورية",
    logLevelLabel: "مستوى السجل",
    logLevel0: "إيقاف",
    logLevel1: "الأخطاء فقط",
    logLevel2: "معلومات التحقق",
    logLevel3: "تفصيلي كامل",
    installAction: "تفعيل الآن",
    applyConfigAction: "حفظ التغييرات",
    uninstallAction: "إلغاء التفعيل",
    checkLogAction: "فحص السجل",
    installing: "جاري التفعيل",
    saving: "جاري الحفظ",
    uninstalling: "جاري الإلغاء",
    swapperTitle: "تبديل إصدارات DLSS",
    swapperSubtitle:
      "اختر أحدث إصدار رسمي موقّع من NVIDIA لكل مكتبة موجودة داخل اللعبة مع حفظ نسخة احتياطية تلقائية.",
    swapperRefreshList: "تحديث قائمة الإصدارات",
    swapperLoadingManifest: "جاري جلب أحدث قائمة إصدارات رسمية",
    swapperNoDllsFound:
      "لم يتم العثور على ملفات DLSS أو XeSS أو FSR قابلة للتبديل داخل مجلد هذه اللعبة.",
    swapperCurrentVer: "الإصدار الحالي",
    swapperOriginalVer: "الأصلي المحفوظ",
    swapperChooseVer: "اختر الإصدار الجديد",
    swapperApply: "تطبيق الإصدار",
    swapperSwapping: "جاري التحميل والتبديل",
    swapperRestore: "استعادة الأصلي",
    swapperRestoring: "جاري الاستعادة",
    swapperCached: "محمّل محلياً",
    swapperKindLabels: {
      dlss: "DLSS Super Resolution",
      dlssG: "DLSS Frame Generation",
      dlssD: "DLSS Ray Reconstruction",
      xess: "Intel XeSS",
      fsr31Dx12: "AMD FSR 3.1 (DX12)",
    },
    logDrawerTitle: "سجل التشغيل",
    refreshLog: "تحديث",
    close: "إغلاق",
    logVerdicts: {
      working: "التعديل يعمل بنجاح داخل اللعبة",
      proxyNotLoaded: "اللعبة لم تحمّل ملف التوجيه الحالي",
      blockedByEnvironment: "التشغيل متوقف بسبب إعداد في النظام",
      blockedByGameGenA: "إصدار DLSS-G في اللعبة قديم وغير مدعوم",
      configError: "خطأ في ملف الإعدادات",
      backendError: "تعذر تحميل المحرك الخلفي",
      crashDetected: "تم رصد تعطل في آخر جلسة",
      noLogYet: "لا يوجد سجل تشغيل بعد",
    },
    logIssueMessages: {
      hags_disabled: "ميزة HAGS معطلة في إعدادات العرض بويندوز.",
      gen_a: "ملف nvngx_dlssg.dll في اللعبة قديم ويحتاج ترقية.",
      config_invalid: "قيمة غير صالحة في dlssg_sm86.ini.",
      proxy_multiple: "يوجد أكثر من ملف توجيه في المجلد.",
      foreign_fg_mod: "يوجد تعديل توليد إطارات آخر يسبب تعارضاً.",
      driver_below_floor: "تعريف NVIDIA أقدم من الإصدار 580.",
      backend_unusable: "ملف sm86_backend.dll مفقود أو محظور.",
      crash: "حدث تعطل مسجل في آخر جلسة.",
    },
    logActiveProxy: "الملف النشط",
    logRuntimeRedirect: "توجيه DLSS",
    logBackendStatus: "المحرك الخلفي",
    logEvaluates: "الإطارات المعالجة",
    logNotFoundHint:
      "شغّل اللعبة مرة واحدة مع تفعيل Frame Generation ثم اضغط تحديث.",
    enableLevel2Hint: "تفعيل تسجيل التحقق",
    packageModalTitle: "حزم Frame Gen (dlssg_for_sm86)",
    packageActive: "نشطة",
    setActive: "اعتماد",
    deletePackage: "حذف",
    capsXefg: "XeSS-FG",
    capsSr: "SR INT8",
    capsRr: "RR INT8",
    sourceLabels: {
      steam: "Steam",
      epic: "Epic",
      gog: "GOG",
      xbox: "Xbox",
      customFolder: "مجلد مخصص",
      manual: "يدوي",
    },
    toastInstalled: "تم تفعيل Frame Gen بنجاح",
    toastConfigSaved: "تم حفظ الإعدادات",
    toastUpgraded: "تمت ترقية الملفات",
    toastProxySwitched: "تم تبديل ملف التوجيه",
    toastUninstalled: "تم إلغاء التفعيل واستعادة النسخ الاحتياطية",
    toastPackageImported: "تم استيراد الحزمة",
    toastGameAdded: "تمت إضافة اللعبة",
    toastGameAddedBlocked: "اللعبة مضافة للعرض فقط — محمية ضد الغش",
    toastDllSwapped: "تم تحديث ملف DLSS بنجاح مع حفظ نسخة احتياطية",
    toastDllRestored: "تمت استعادة الملف الأصلي للعبة",
    engineSyncingHint: "جاري تجهيز أحدث إصدار من محرك Frame Gen تلقائياً...",
    toastEngineAutoUpdated: "تم تحديث محرك Frame Gen تلقائياً إلى الإصدار",
    toastEngineOfflineNeeded:
      "تعذر تحميل محرك Frame Gen بدون إنترنت — اتصل بالإنترنت لمرة واحدة ليتم تحميله تلقائياً.",
    supportButton: "دعم",
    supportTitle: "دعم التطوير",
    supportSubtitle:
      "تطبيق FrameShift مجاني بالكامل. إذا أفادك التطبيق وحاب تدعم التحديثات والمشاريع القادمة:",
    supportKofiAction: "ادعمني عبر Ko-fi",
    supportKofiHint: "يقبل PayPal والبطاقات البنكية",
    supportDirectTransfers: "أو عبر التحويل المباشر (بدون عمولة)",
    supportCopy: "نسخ",
    supportCopied: "تم النسخ",
    supportRedotNote: "تحويل داخلي فوري عبر RedotPay UID",
    supportBinanceNote: "تحويل داخلي عبر Binance UID",
    appUpdateAvailable: "يتوفر تحديث جديد لتطبيق FrameShift",
    appUpdateNow: "تحديث الآن",
    appUpdating: "جاري تحميل التحديث...",
    hagsFixBanner:
      "ميزة تسريع الجدولة (HAGS) معطّلة في ويندوز — فعّلها لتعمل ميزة Frame Generation.",
    hagsFixButton: "فتح إعدادات الرسوميات",
    dlss4PresetTitle: "نموذج DLSS 4 (تعريف NVIDIA)",
    dlss4PresetSubtitle:
      "إجبار اللعبة على استخدام نموذج Transformer الجديد (Preset K) لأوضح صورة بدون برامج إضافية.",
    dlss4PresetDefault: "افتراضي اللعبة",
    dlss4PresetLatest: "الأحدث (موصى به)",
    dlss4PresetK: "Preset K (DLSS 4)",
    dlss4PresetJ: "Preset J",
    dlss4PresetE: "Preset E",
    toastDlssPresetSaved: "تم تطبيق إعداد نموذج DLSS 4 على ملف تعريف اللعبة",
    restoreAllAction: "استعادة كل الألعاب",
    restoreAllConfirm: "تأكيد استعادة الكل؟",
    restoringAll: "جاري الاستعادة...",
    toastRestoredAll: "تمت استعادة ملفات الألعاب الأصلية بنجاح",
    optiUpscalerTitle: "محرك رفع الدقة (Upscaler)",
    optiFsr4Title: "AMD FSR 4.1.2 (موصى به)",
    optiFsr4Desc: "أوضح صورة وأقل تشويش — يدعم RX 6000/7000/9000 رسمياً وRX 5000/GTX عبر INT8 Lite",
    optiFsr31Title: "AMD FSR 3.1 (أخف أداءً)",
    optiFsr31Desc: "خيار سريع وخفيف للألعاب الثقيلة أو الكروت الأقدم",
    optiXessTitle: "Intel XeSS 3",
    optiXessDesc: "محرك بديل متوازن يعمل على معظم الكروت",
    optiInt8Title: "وضع التوافق مع كرت الشاشة (INT8)",
    optiInt8Auto: "تلقائي (RX 6000 / 7000 / 9000)",
    optiInt8Lite: "FSR 4 Lite (RX 5000 / GTX)",
    optiInt8Full: "إجبار INT8 كامل",
    optiFgTitle: "توليد الإطارات (Frame Generation)",
    optiFgFsr: "FSR-FG (يعمل في أغلب الألعاب)",
    optiFgNukem: "Nukem FSR3 (عبر DLSS-FG)",
    optiFgOff: "إيقاف",
    optiSpoofLabel: "تفعيل محاكاة NVIDIA DXGI (Fakenvapi) لفتح خيارات DLSS على كروت AMD / Intel",
    optiWatermarkLabel: "إظهار علامة التحقق داخل اللعبة (تؤكد عمل FSR4-i8 / FSR4L-i8)",
    optiProxyLabel: "ملف التوجيه (Proxy DLL)",
    optiInstallAction: "تفعيل FSR 4 / OptiScaler",
    optiInstalling: "جاري التحميل والتفعيل...",
    optiCredit: "يعمل بمحرك OptiScaler المجاني مفتوح المصدر — اضغط Insert داخل اللعبة لفتح القائمة",
    optiGpuNoteRdna4: "كرت RX 9000 يدعم FSR 4.1.2 (FP8) وتوليد الإطارات FSR-FG 4.0.2 بشكل أصلي.",
    optiGpuNoteRdna23: "كرتك يدعم FSR 4.1.2 (INT8) رسمياً عبر FFX 2.4 مع توليد الإطارات FSR-FG.",
    optiGpuNoteLegacy: "تم ضبط FSR 4 Lite (INT8) تلقائياً لكرتك — ويمكنك التبديل إلى FSR 3.1 لأعلى أداء.",
    optiGpuNoteRtx: "يتيح تجربة AMD FSR 4.1.2 وXeSS وتوليد إطارات FSR-FG كبديل داخل هذه اللعبة.",
    toastOptiInstalled: "تم تفعيل FSR 4 / OptiScaler بنجاح (اضغط Insert داخل اللعبة للقائمة)",
    toastOptiUninstalled: "تم إلغاء OptiScaler واستعادة الملفات الأصلية",
    arabicPageTitle: "تعريب الألعاب",
    arabicPageSubtitle: "اختر لعبة لتثبيت تعريبها مباشرة على جهازك",
    arabicSearchPlaceholder: "بحث",
    arabicRefresh: "تحديث القائمة",
    arabicInstallLocal: "تثبيت ملف محلي",
    arabicLocalSelectGame: "اختر مجلد اللعبة لتعريبها",
    arabicLocalPickPatch: "اختر ملف التعريب",
    arabicEmptyTitle: "لا توجد تعريبات متاحة حالياً",
    arabicEmptyDesc:
      "تظهر الألعاب المعرّبة هنا تلقائياً فور إضافتها إلى القائمة",
    arabicFooterNotice:
      "تتحدّث القائمة تلقائياً مع إضافة ألعاب جديدة دون الحاجة لتحديث التطبيق",
    arabicInstalledBadge: "معرّب",
    arabicDetectedOnPc: "مثبّتة على جهازك",
    arabicInstallAction: "تثبيت التعريب",
    arabicPickFolderAndInstall: "اختيار المجلد والتثبيت",
    arabicInstalling: "جاري التثبيت...",
    arabicRemoveAction: "إزالة التعريب",
    arabicRemoving: "جاري الإزالة...",
    arabicTranslatorPrefix: "التعريب:",
    arabicSourceLink: "المصدر",
    arabicInstalledLocalTitle: "تعريبات محلية",
    arabicRunInstallerAction: "تثبيت التعريب",
    arabicRunningInstaller: "جاري التجهيز...",
    toastArabicInstalled: "تم تثبيت التعريب بنجاح",
    toastArabicInstallerLaunched: "تم فتح مثبّت التعريب",
    toastArabicRemoved: "تمت إزالة التعريب واستعادة الملفات الأصلية",
    rtx40MfgCardTitle: "فتح 3X / 4X / 6X لكروت RTX 4000 (MFG Unlocker)",
    rtx40MfgCardDesc:
      "محرك MFG Unlocker المخصّص لكروت RTX 4000 — يفتح مضاعفات 3X و 4X حتى 6X و Dynamic MFG مع إصلاح توزيع الإطارات (ملف DLL واحد، ويزيل أي محرك سابق تلقائياً لمنع التعارض).",
    rtx40MfgProxyLabel: "ملف التوجيه (Proxy DLL)",
    rtx40MfgInstallAction: "تفعيل MFG Unlocker (3X / 4X / 6X)",
    rtx40MfgSwitchProxyAction: "تطبيق ملف التوجيه المختار",
    rtx40MfgInstalling: "جاري التحميل والتحقق من SHA-256 والتفعيل...",
    rtx40MfgUninstallAction: "إلغاء MFG Unlocker",
    rtx40MfgBackspaceHint:
      "شغّل اللعبة وفعّل Frame Generation، ثم اضغط Backspace لفتح قائمة 3X / 4X / 6X داخل اللعبة.",
    rtx40MfgCredit:
      "محرك dashdogy/MFG-Unlocker مفتوح المصدر — إذا لم تعمل اللعبة جرب تغيير ملف التوجيه إلى winmm.dll أو dxgi.dll.",
    toastMfgUnlockerInstalled:
      "تم تفعيل MFG Unlocker بنجاح — اضغط Backspace داخل اللعبة لفتح القائمة",
    toastMfgUnlockerUninstalled:
      "تم إلغاء MFG Unlocker واستعادة ملفات اللعبة الأصلية",
    rtx50MfgCardTitle: "تفعيل Multi-Frame Gen الرسمي (تعريف NVIDIA — RTX 5000)",
    rtx50MfgCardDesc:
      "يفرض 2X أو 3X أو 4X مباشرة من تعريف NVIDIA بالهاردوير وبأداء أصلي 100% بدون حقن أي ملف DLL.",
    rtx50MfgProxyHint:
      "محرك dlssg_for_sm86 بالأسفل اختياري على RTX 5000 (يفيد فقط لفتح 5X / 6X أو XeSS-FG).",
    rtx50MfgDefault: "افتراضي اللعبة",
    toastMfgDriverSaved: "تم تطبيق مضاعف الإطارات الرسمي في تعريف NVIDIA",
    spoofArchModeLabel: "تزييف معمارية الكرت للعبة",
    spoofArchAuto: "تلقائي (Auto)",
    spoofArchForceOn: "مفعّل دائماً (1)",
    spoofArchForceOff: "معطّل (0)",
    spoofArchValueLabel: "المعمارية المبلّغ عنها",
    spoofArchValueAuto: "تلقائي (Auto)",
    spoofArchValueAda: "Ada (RTX 4000)",
    spoofArchValueBlackwell: "Blackwell (RTX 5000)",
    summarySpoofArch: "معمارية التزييف",
  },
  en: {
    appName: "FrameShift",
    navLibrary: "Library",
    navArabic: "Arabic Patches",
    navPackages: "Packages",
    backToLibrary: "Back to library",
    tabFrameGen: "DLSS Frame Gen",
    tabOptiScaler: "FSR 4 / OptiScaler",
    tabDlssSwapper: "DLSS Swapper",
    systemReady: "Ready",
    systemAttention: "Check driver",
    driver: "Driver",
    hagsOn: "HAGS On",
    hagsOff: "HAGS Off",
    hagsUnknown: "HAGS Unknown",
    noPackage: "Import Frame Gen ZIP",
    importZip: "Import ZIP",
    detectedZipBanner: "Ready-to-import archive found in Downloads:",
    importNow: "Import now",
    scanGames: "Refresh",
    scanning: "Scanning",
    addGame: "Add game",
    addFolder: "Choose game folder",
    customFolders: "Scan folders",
    addScanFolder: "Add folder",
    searchGames: "Search games",
    filterAll: "All",
    filterSafe: "Safe only",
    filterInstalled: "Enabled",
    emptyLibraryTitle: "No games found",
    emptyLibraryHint:
      "Refresh to scan installed stores automatically, or drop any game folder here.",
    dropOverlayTitle: "Drop folder or archive here",
    dropOverlaySub: "Game folder to add a title, or ZIP to import a package",
    installedBadge: "Enabled",
    installedExternalBadge: "Manual install",
    notInstalledBadge: "Off",
    blockedBadge: "Online • Protected",
    upgradeAvailable: "Newer Frame Gen package available",
    upgradeNow: "Upgrade",
    antiCheatBlockedTitle: "Disabled to protect your account",
    antiCheatBlockedBody:
      "This title uses online anti-cheat protection. Modifying DLL files for Frame Generation or DLSS swapping can trigger permanent bans, so FrameShift locks this game automatically.",
    antiCheatDetectedLabel: "Detected protection",
    antiCheatSafeNote: "Use FrameShift only in single-player titles.",
    genAUpgradeNote:
      "This game ships a legacy DLSS-G file. It will be upgraded automatically to official NVIDIA 310.9.16 with a backup.",
    genAUpgradeToggle: "Upgrade DLSS-G automatically (backed up on disk)",
    vulkanWarning: "Vulkan-only title. Frame Generation supports DirectX 12 only.",
    legacyCleanupNotice: "Legacy 0.3.x files will be cleaned automatically.",
    exeLabel: "Executable",
    changeExe: "Change EXE",
    openFolder: "Open folder",
    launchGame: "Launch game",
    removeGame: "Remove",
    modeSectionTitle: "Performance mode",
    presetRecommended: "Balanced (Recommended)",
    presetRecommendedDesc: "Bit-exact image quality with smooth frames",
    presetMaxPerf: "Max Performance",
    presetMaxPerfDesc: "Highest framerate for demanding games",
    presetXess: "XeSS-FG Alternative",
    presetXessDesc: "Alternative engine if DLSS doesn't fit this title",
    multiplierLabel: "Frame multiplier",
    gameDefault: "Auto",
    summaryTitle: "Summary",
    summaryProxy: "Proxy DLL",
    summaryPackage: "Active package",
    summaryApi: "Graphics API",
    advancedSectionToggle: "Advanced settings & diagnostics",
    proxySectionTitle: "Auto-selected proxy DLL",
    proxyReasons: {
      imported_utility: "Imported directly with zero folder conflicts",
      dynamic_utility_default: "Safest standard proxy outside the render path",
      imported_render_path: "Only conflict-free render-path proxy available",
      fallback_render_path: "Fallback because utility slots have conflicts",
      none_available: "All proxy slots conflict with existing mods",
    },
    proxyImported: "Imported",
    proxyAvailable: "Available",
    proxyActive: "Active",
    proxyConflict: "Used by",
    proxyVulkanSkip: "Skipped (Vulkan)",
    switchNextProxy: "Try next proxy",
    allowBackupForeign: "Back up and replace conflicting DLL",
    dlssTierLabel: "Optimization tier",
    dlssTier0: "0 — Stock",
    dlssTier1: "1 — Bit-exact",
    dlssTier2: "2 — Fast",
    dlssTier3: "3 — Fastest",
    presetLabel: "Render preset",
    presetA: "A — Default",
    presetB: "B — UI recomposition",
    presetC: "C — FG Lite",
    flowResLabel: "Optical flow",
    srLabel: "DLSS Super Resolution",
    rrLabel: "Ray Reconstruction",
    packMissingSr: "Not in active package",
    packMissingRr: "Not in active package",
    debugHudLabel: "Show in-game Debug HUD",
    toggleKeyLabel: "FP16 A/B toggle key",
    logLevelLabel: "Log level",
    logLevel0: "Off",
    logLevel1: "Errors only",
    logLevel2: "Info (verify load)",
    logLevel3: "Verbose",
    installAction: "Enable now",
    applyConfigAction: "Save changes",
    uninstallAction: "Disable & remove",
    checkLogAction: "Check log",
    installing: "Enabling",
    saving: "Saving",
    uninstalling: "Removing",
    swapperTitle: "DLSS Swapper",
    swapperSubtitle:
      "Upgrade any detected upscaler DLL in this game to an official signed version with automatic backup.",
    swapperRefreshList: "Refresh catalog",
    swapperLoadingManifest: "Loading official version catalog",
    swapperNoDllsFound:
      "No swappable DLSS, XeSS, or FSR DLL files were found in this game folder.",
    swapperCurrentVer: "Installed",
    swapperOriginalVer: "Backup",
    swapperChooseVer: "Choose version",
    swapperApply: "Swap DLL",
    swapperSwapping: "Downloading & swapping",
    swapperRestore: "Restore original",
    swapperRestoring: "Restoring",
    swapperCached: "Cached",
    swapperKindLabels: {
      dlss: "DLSS Super Resolution",
      dlssG: "DLSS Frame Generation",
      dlssD: "DLSS Ray Reconstruction",
      xess: "Intel XeSS",
      fsr31Dx12: "AMD FSR 3.1 (DX12)",
    },
    logDrawerTitle: "Runtime log",
    refreshLog: "Refresh",
    close: "Close",
    logVerdicts: {
      working: "Active and working",
      proxyNotLoaded: "Game did not load the proxy",
      blockedByEnvironment: "Blocked by system setting",
      blockedByGameGenA: "Legacy Gen-A DLSS-G refused",
      configError: "Invalid INI configuration",
      backendError: "Backend load failed",
      crashDetected: "Crash logged in last run",
      noLogYet: "No log yet",
    },
    logIssueMessages: {
      hags_disabled: "Hardware-Accelerated GPU Scheduling (HAGS) is off.",
      gen_a: "Legacy nvngx_dlssg.dll needs upgrade to 310.x.",
      config_invalid: "Invalid value in dlssg_sm86.ini.",
      proxy_multiple: "Multiple proxy DLLs found.",
      foreign_fg_mod: "Conflicting frame generation mod loaded.",
      driver_below_floor: "NVIDIA driver is older than R580.",
      backend_unusable: "sm86_backend.dll missing or blocked.",
      crash: "Crash recorded in last session.",
    },
    logActiveProxy: "Active proxy",
    logRuntimeRedirect: "DLSS redirect",
    logBackendStatus: "Backend",
    logEvaluates: "Evaluates",
    logNotFoundHint:
      "Launch the game once with Frame Generation enabled, then refresh.",
    enableLevel2Hint: "Enable diagnostic logging",
    packageModalTitle: "Frame Gen packages (dlssg_for_sm86)",
    packageActive: "Active",
    setActive: "Use",
    deletePackage: "Delete",
    capsXefg: "XeSS-FG",
    capsSr: "SR INT8",
    capsRr: "RR INT8",
    sourceLabels: {
      steam: "Steam",
      epic: "Epic",
      gog: "GOG",
      xbox: "Xbox",
      customFolder: "Folder",
      manual: "Manual",
    },
    toastInstalled: "Frame Gen enabled",
    toastConfigSaved: "Settings saved",
    toastUpgraded: "Files upgraded",
    toastProxySwitched: "Proxy switched",
    toastUninstalled: "Removed and backups restored",
    toastPackageImported: "Package imported",
    toastGameAdded: "Game added",
    toastGameAddedBlocked: "Added read-only — protected by Anti-Cheat",
    toastDllSwapped: "DLL upgraded with backup saved",
    toastDllRestored: "Original DLL restored",
    engineSyncingHint: "Fetching latest Frame Gen engine automatically...",
    toastEngineAutoUpdated: "Frame Gen engine updated automatically to",
    toastEngineOfflineNeeded:
      "Could not fetch Frame Gen engine offline — connect once so FrameShift can download it automatically.",
    supportButton: "Support",
    supportTitle: "Support Development",
    supportSubtitle:
      "FrameShift is completely free. If it saved you time or boosted your FPS, you can support ongoing updates:",
    supportKofiAction: "Buy me a coffee on Ko-fi",
    supportKofiHint: "Supports PayPal & bank cards",
    supportDirectTransfers: "Or direct transfers (zero platform fee)",
    supportCopy: "Copy",
    supportCopied: "Copied",
    supportRedotNote: "Instant internal transfer via RedotPay UID",
    supportBinanceNote: "Internal transfer via Binance UID",
    appUpdateAvailable: "A new FrameShift update is available",
    appUpdateNow: "Update now",
    appUpdating: "Downloading update...",
    hagsFixBanner:
      "Hardware-Accelerated GPU Scheduling (HAGS) is turned off in Windows — required for Frame Generation.",
    hagsFixButton: "Open Graphics Settings",
    dlss4PresetTitle: "DLSS 4 Model Preset (NVIDIA Driver)",
    dlss4PresetSubtitle:
      "Force NVIDIA's latest Transformer model (Preset K) for sharper motion clarity — no external tools needed.",
    dlss4PresetDefault: "Game Default",
    dlss4PresetLatest: "Latest (Recommended)",
    dlss4PresetK: "Preset K (DLSS 4)",
    dlss4PresetJ: "Preset J",
    dlss4PresetE: "Preset E",
    toastDlssPresetSaved: "NVIDIA DLSS 4 model preset saved for this game",
    restoreAllAction: "Restore all games",
    restoreAllConfirm: "Confirm restore all?",
    restoringAll: "Restoring...",
    toastRestoredAll: "Original game files restored cleanly",
    optiUpscalerTitle: "Upscaler Engine",
    optiFsr4Title: "AMD FSR 4.1.2 (Recommended)",
    optiFsr4Desc: "Sharpest AI upscaling — official INT8 on RX 6000/7000/9000 and INT8 Lite for RX 5000/GTX",
    optiFsr31Title: "AMD FSR 3.1 (Lighter)",
    optiFsr31Desc: "Fast analytical upscaler for heavier titles or older GPUs",
    optiXessTitle: "Intel XeSS 3",
    optiXessDesc: "Clean alternative upscaler across AMD, Intel & NVIDIA",
    optiInt8Title: "FSR 4 INT8 Compatibility Mode",
    optiInt8Auto: "Auto (RX 6000 / 7000 / 9000)",
    optiInt8Lite: "FSR 4 Lite (RX 5000 / GTX)",
    optiInt8Full: "Force Full INT8",
    optiFgTitle: "Frame Generation",
    optiFgFsr: "FSR-FG (Universal)",
    optiFgNukem: "Nukem FSR3 (via DLSS-FG)",
    optiFgOff: "Off",
    optiSpoofLabel: "Enable NVIDIA DXGI spoofing (Fakenvapi) to unlock DLSS inputs on AMD / Intel",
    optiWatermarkLabel: "Show live FSR 4 verification watermark in-game",
    optiProxyLabel: "Proxy DLL filename",
    optiInstallAction: "Enable FSR 4 / OptiScaler",
    optiInstalling: "Downloading & enabling...",
    optiCredit: "Powered by free open-source OptiScaler — press Insert in-game to open overlay",
    optiGpuNoteRdna4: "Your RX 9000 GPU supports native FSR 4.1.2 (FP8) and FSR-FG 4.0.2.",
    optiGpuNoteRdna23: "Your Radeon GPU supports official FSR 4.1.2 (INT8) via FFX 2.4 + FSR-FG.",
    optiGpuNoteLegacy: "Auto-configured with FSR 4 Lite (INT8) for your GPU — switch to FSR 3.1 if needed for FPS.",
    optiGpuNoteRtx: "Optional AMD FSR 4.1.2 / XeSS + FSR-FG engine for this game.",
    toastOptiInstalled: "FSR 4 / OptiScaler enabled (press Insert in-game for overlay)",
    toastOptiUninstalled: "OptiScaler removed and original files restored",
    arabicPageTitle: "Arabic Translations",
    arabicPageSubtitle: "Select a game to install its Arabic translation",
    arabicSearchPlaceholder: "Search",
    arabicRefresh: "Refresh",
    arabicInstallLocal: "Install local file",
    arabicLocalSelectGame: "Choose game folder",
    arabicLocalPickPatch: "Select patch archive",
    arabicEmptyTitle: "No translations available yet",
    arabicEmptyDesc: "New games appear here automatically as they are added",
    arabicFooterNotice:
      "New translations are added continuously without requiring an app update",
    arabicInstalledBadge: "Translated",
    arabicDetectedOnPc: "Installed on PC",
    arabicInstallAction: "Install Arabic Patch",
    arabicPickFolderAndInstall: "Choose folder & install",
    arabicInstalling: "Installing...",
    arabicRemoveAction: "Remove patch",
    arabicRemoving: "Removing...",
    arabicTranslatorPrefix: "By:",
    arabicSourceLink: "Source",
    arabicInstalledLocalTitle: "Local patches",
    arabicRunInstallerAction: "Install Arabic Patch",
    arabicRunningInstaller: "Preparing...",
    toastArabicInstalled: "Arabic patch installed",
    toastArabicInstallerLaunched: "Arabic installer opened",
    toastArabicRemoved: "Arabic patch removed and original files restored",
    rtx40MfgCardTitle: "Unlock 3X / 4X / 6X on RTX 4000 (MFG Unlocker)",
    rtx40MfgCardDesc:
      "Dedicated Universal MFG Unlocker engine for RTX 4000 GPUs — unlocks 3X, 4X up to 6X and Dynamic MFG with Ada frame-pacing fixes (single DLL, automatically removes any conflicting mod first).",
    rtx40MfgProxyLabel: "Proxy DLL filename",
    rtx40MfgInstallAction: "Enable MFG Unlocker (3X / 4X / 6X)",
    rtx40MfgSwitchProxyAction: "Apply selected proxy DLL",
    rtx40MfgInstalling: "Downloading, verifying SHA-256 & enabling...",
    rtx40MfgUninstallAction: "Disable MFG Unlocker",
    rtx40MfgBackspaceHint:
      "Launch the game, enable Frame Generation, then press Backspace to open the 3X / 4X / 6X menu in-game.",
    rtx40MfgCredit:
      "Powered by open-source dashdogy/MFG-Unlocker — switch proxy DLL (e.g. winmm.dll or dxgi.dll) if a title doesn't load version.dll.",
    toastMfgUnlockerInstalled:
      "MFG Unlocker enabled — press Backspace in-game to open the menu",
    toastMfgUnlockerUninstalled:
      "MFG Unlocker removed and original game files restored",
    rtx50MfgCardTitle: "Native Multi-Frame Gen Override (NVIDIA Driver — RTX 5000)",
    rtx50MfgCardDesc:
      "Forces 2X, 3X, or 4X directly in your NVIDIA driver with native hardware performance and zero DLL injection.",
    rtx50MfgProxyHint:
      "The dlssg_for_sm86 proxy below is optional on RTX 5000 (only needed for 5X / 6X or XeSS-FG).",
    rtx50MfgDefault: "Game default",
    toastMfgDriverSaved: "Native NVIDIA driver Multi-Frame Gen override saved",
    spoofArchModeLabel: "Spoof GPU architecture to game",
    spoofArchAuto: "Auto",
    spoofArchForceOn: "Force enabled (1)",
    spoofArchForceOff: "Disabled (0)",
    spoofArchValueLabel: "Reported architecture",
    spoofArchValueAuto: "Auto",
    spoofArchValueAda: "Ada (RTX 4000)",
    spoofArchValueBlackwell: "Blackwell (RTX 5000)",
    summarySpoofArch: "Spoofed arch",
  },
};
