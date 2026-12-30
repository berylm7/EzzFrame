use crate::models::{
    AppError, DlssMfgDriverOverride, DlssMfgDriverStatus, DlssPresetOverride, DlssPresetStatus,
};
use std::ffi::{c_void, CStr};
use std::mem::{size_of, transmute, zeroed};
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};

// Official NVIDIA NVAPI interface IDs
const ID_NVAPI_INITIALIZE: u32 = 0x0150E828;
const ID_NVAPI_UNLOAD: u32 = 0xD22BDD7E;
const ID_DRS_CREATE_SESSION: u32 = 0x0694D52E;
const ID_DRS_DESTROY_SESSION: u32 = 0xDAD9CFF8;
const ID_DRS_LOAD_SETTINGS: u32 = 0x375DBD6B;
const ID_DRS_SAVE_SETTINGS: u32 = 0xFCBC7E14;
const ID_DRS_GET_BASE_PROFILE: u32 = 0xDA8466A0;
const ID_DRS_FIND_APP_BY_NAME: u32 = 0xEEE566B2;
const ID_DRS_CREATE_PROFILE: u32 = 0xCC176068;
const ID_DRS_CREATE_APP: u32 = 0x4347A9DE;
const ID_DRS_GET_SETTING: u32 = 0x73BF8338;
const ID_DRS_SET_SETTING: u32 = 0x577DD202;
const ID_DRS_DELETE_PROFILE_SETTING: u32 = 0xE4A26362;

// Official NVIDIA Driver Restricted Setting (DRS) IDs for DLSS 4 Model & MFG Overrides
const SETTING_NGX_DLSS_SR_OVERRIDE: u32 = 0x10E41E01;
const SETTING_NGX_DLSS_SR_OVERRIDE_PRESET: u32 = 0x10E41DF3;
const SETTING_NGX_DLSS_FG_OVERRIDE: u32 = 0x10E41E03;
const SETTING_NGX_DLSSG_MULTI_FRAME_COUNT: u32 = 0x104D6667;

const PRESET_VAL_LATEST: u32 = 0x00FF_FFFF;
const PRESET_VAL_K: u32 = 0x0000_000B;
const PRESET_VAL_J: u32 = 0x0000_000A;
const PRESET_VAL_E: u32 = 0x0000_0005;

const MFG_COUNT_2X: u32 = 0x0000_0001;
const MFG_COUNT_3X: u32 = 0x0000_0002;
const MFG_COUNT_4X: u32 = 0x0000_0003;

const NVAPI_OK: i32 = 0;
const NVAPI_PROFILE_NAME_IN_USE: i32 = -167;
const NVDRS_DWORD_TYPE: u32 = 0;
const NVAPI_UNICODE_STRING_MAX: usize = 2048;
const NVAPI_BINARY_DATA_MAX: usize = 4096;

#[repr(C, packed(4))]
struct NvdrsBinarySetting {
    value_length: u32,
    value_data: [u8; NVAPI_BINARY_DATA_MAX],
}

#[repr(C, packed(4))]
struct NvdrsSettingV1 {
    version: u32,
    setting_name: [u16; NVAPI_UNICODE_STRING_MAX],
    setting_id: u32,
    setting_type: u32,
    setting_location: u32,
    is_current_predefined: u32,
    is_predefined_valid: u32,
    predefined_raw: NvdrsBinarySetting, // 4100 bytes — max union member
    current_raw: NvdrsBinarySetting,    // 4100 bytes — max union member
}

impl NvdrsSettingV1 {
    fn new_dword(setting_id: u32, value: u32) -> Self {
        let mut s: Self = unsafe { zeroed() };
        s.version = make_nvapi_version::<Self>(1);
        s.setting_id = setting_id;
        s.setting_type = NVDRS_DWORD_TYPE;
        s.current_raw.value_length = value; // First u32 of the currentValue union = u32CurrentValue
        s
    }

    fn new_query() -> Self {
        let mut s: Self = unsafe { zeroed() };
        s.version = make_nvapi_version::<Self>(1);
        s
    }

    fn current_u32(&self) -> u32 {
        // Safe copy from packed field
        let val = self.current_raw.value_length;
        val
    }
}

#[repr(C)]
struct NvdrsProfileV1 {
    version: u32,
    profile_name: [u16; NVAPI_UNICODE_STRING_MAX],
    gpu_support: u32,
    is_predefined: u32,
    num_of_apps: u32,
    num_of_settings: u32,
}

impl NvdrsProfileV1 {
    fn new(name: &str) -> Self {
        let mut p: Self = unsafe { zeroed() };
        p.version = make_nvapi_version::<Self>(1);
        write_wide_buf(&mut p.profile_name, name);
        p.gpu_support = 1; // GeForce
        p
    }
}

#[repr(C)]
struct NvdrsApplicationV1 {
    version: u32,
    is_predefined: u32,
    app_name: [u16; NVAPI_UNICODE_STRING_MAX],
    user_friendly_name: [u16; NVAPI_UNICODE_STRING_MAX],
    launcher: [u16; NVAPI_UNICODE_STRING_MAX],
}

impl NvdrsApplicationV1 {
    fn new_query() -> Self {
        let mut a: Self = unsafe { zeroed() };
        a.version = make_nvapi_version::<Self>(1);
        a
    }

    fn new_create(exe_name: &str, friendly_name: &str) -> Self {
        let mut a: Self = unsafe { zeroed() };
        a.version = make_nvapi_version::<Self>(1);
        write_wide_buf(&mut a.app_name, exe_name);
        write_wide_buf(&mut a.user_friendly_name, friendly_name);
        a
    }
}

const fn make_nvapi_version<T>(ver: u32) -> u32 {
    (size_of::<T>() as u32) | (ver << 16)
}

fn write_wide_buf(buf: &mut [u16; NVAPI_UNICODE_STRING_MAX], s: &str) {
    let mut i = 0;
    for u in std::ffi::OsStr::new(s).encode_wide() {
        if i + 1 >= NVAPI_UNICODE_STRING_MAX {
            break;
        }
        buf[i] = u;
        i += 1;
    }
    buf[i] = 0;
}

type QueryInterfaceFn = unsafe extern "C" fn(u32) -> *const c_void;
type InitializeFn = unsafe extern "C" fn() -> i32;
type UnloadFn = unsafe extern "C" fn() -> i32;
type CreateSessionFn = unsafe extern "C" fn(*mut *mut c_void) -> i32;
type DestroySessionFn = unsafe extern "C" fn(*mut c_void) -> i32;
type LoadSettingsFn = unsafe extern "C" fn(*mut c_void) -> i32;
type SaveSettingsFn = unsafe extern "C" fn(*mut c_void) -> i32;
type GetBaseProfileFn = unsafe extern "C" fn(*mut c_void, *mut *mut c_void) -> i32;
type FindAppByNameFn = unsafe extern "C" fn(
    *mut c_void,
    *mut u16,
    *mut *mut c_void,
    *mut NvdrsApplicationV1,
) -> i32;
type CreateProfileFn =
    unsafe extern "C" fn(*mut c_void, *mut NvdrsProfileV1, *mut *mut c_void) -> i32;
type CreateAppFn =
    unsafe extern "C" fn(*mut c_void, *mut c_void, *mut NvdrsApplicationV1) -> i32;
type GetSettingFn =
    unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *mut NvdrsSettingV1) -> i32;
type SetSettingFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut NvdrsSettingV1) -> i32;
type DeleteSettingFn = unsafe extern "C" fn(*mut c_void, *mut c_void, u32) -> i32;

struct NvapiLib {
    module: HMODULE,
    unload: Option<UnloadFn>,
    create_session: CreateSessionFn,
    destroy_session: DestroySessionFn,
    load_settings: LoadSettingsFn,
    save_settings: SaveSettingsFn,
    #[allow(dead_code)]
    get_base_profile: GetBaseProfileFn,
    find_app_by_name: FindAppByNameFn,
    create_profile: CreateProfileFn,
    create_app: CreateAppFn,
    get_setting: GetSettingFn,
    set_setting: SetSettingFn,
    delete_setting: DeleteSettingFn,
}

impl Drop for NvapiLib {
    fn drop(&mut self) {
        if !self.module.is_null() {
            unsafe {
                if let Some(unload) = self.unload {
                    let _ = unload();
                }
                FreeLibrary(self.module);
            }
        }
    }
}

impl NvapiLib {
    fn load() -> Option<Self> {
        let dll_name: Vec<u16> = std::ffi::OsStr::new("nvapi64.dll")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let module = unsafe {
            LoadLibraryExW(
                dll_name.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if module.is_null() {
            return None;
        }
        let proc_name = match CStr::from_bytes_with_nul(b"nvapi_QueryInterface\0") {
            Ok(p) => p,
            Err(_) => {
                unsafe { FreeLibrary(module) };
                return None;
            }
        };
        let Some(qi_ptr) = (unsafe { GetProcAddress(module, proc_name.as_ptr() as *const u8) }) else {
            unsafe { FreeLibrary(module) };
            return None;
        };
        let qi: QueryInterfaceFn = unsafe { transmute(qi_ptr) };

        macro_rules! resolve {
            ($id:expr, $ty:ty) => {{
                let ptr = unsafe { qi($id) };
                if ptr.is_null() {
                    unsafe { FreeLibrary(module) };
                    return None;
                }
                unsafe { transmute::<*const c_void, $ty>(ptr) }
            }};
        }

        let init: InitializeFn = resolve!(ID_NVAPI_INITIALIZE, InitializeFn);
        if unsafe { init() } != NVAPI_OK {
            unsafe { FreeLibrary(module) };
            return None;
        }
        let unload_ptr = unsafe { qi(ID_NVAPI_UNLOAD) };
        let unload = if unload_ptr.is_null() {
            None
        } else {
            Some(unsafe { transmute::<*const c_void, UnloadFn>(unload_ptr) })
        };

        Some(Self {
            module,
            unload,
            create_session: resolve!(ID_DRS_CREATE_SESSION, CreateSessionFn),
            destroy_session: resolve!(ID_DRS_DESTROY_SESSION, DestroySessionFn),
            load_settings: resolve!(ID_DRS_LOAD_SETTINGS, LoadSettingsFn),
            save_settings: resolve!(ID_DRS_SAVE_SETTINGS, SaveSettingsFn),
            get_base_profile: resolve!(ID_DRS_GET_BASE_PROFILE, GetBaseProfileFn),
            find_app_by_name: resolve!(ID_DRS_FIND_APP_BY_NAME, FindAppByNameFn),
            create_profile: resolve!(ID_DRS_CREATE_PROFILE, CreateProfileFn),
            create_app: resolve!(ID_DRS_CREATE_APP, CreateAppFn),
            get_setting: resolve!(ID_DRS_GET_SETTING, GetSettingFn),
            set_setting: resolve!(ID_DRS_SET_SETTING, SetSettingFn),
            delete_setting: resolve!(ID_DRS_DELETE_PROFILE_SETTING, DeleteSettingFn),
        })
    }

    fn create_profile_unique(
        &self,
        session: *mut c_void,
        game_name: &str,
        exe_name: &str,
    ) -> Result<*mut c_void, i32> {
        let candidates = [
            format!("FrameShift: {game_name}"),
            format!("FrameShift: {game_name} ({exe_name})"),
            format!("FrameShift: {exe_name}"),
        ];
        let mut last_err = -1;
        for name in candidates {
            let mut profile: *mut c_void = std::ptr::null_mut();
            let mut prof_info = NvdrsProfileV1::new(&name);
            let st = unsafe { (self.create_profile)(session, &mut prof_info, &mut profile) };
            if st == NVAPI_OK && !profile.is_null() {
                return Ok(profile);
            }
            last_err = st;
            if st != NVAPI_PROFILE_NAME_IN_USE {
                break;
            }
        }
        Err(last_err)
    }
}

struct DrsSession<'a> {
    lib: &'a NvapiLib,
    handle: *mut c_void,
}

impl<'a> DrsSession<'a> {
    fn open(lib: &'a NvapiLib) -> Result<Self, i32> {
        let mut handle: *mut c_void = std::ptr::null_mut();
        let st = unsafe { (lib.create_session)(&mut handle) };
        if st != NVAPI_OK || handle.is_null() {
            return Err(st);
        }
        let st = unsafe { (lib.load_settings)(handle) };
        if st != NVAPI_OK {
            unsafe { (lib.destroy_session)(handle) };
            return Err(st);
        }
        Ok(Self { lib, handle })
    }
}

impl<'a> Drop for DrsSession<'a> {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                (self.lib.destroy_session)(self.handle);
            }
        }
    }
}

pub fn preset_to_hex(preset: DlssPresetOverride) -> Option<u32> {
    match preset {
        DlssPresetOverride::Default => None,
        DlssPresetOverride::Latest => Some(PRESET_VAL_LATEST),
        DlssPresetOverride::PresetK => Some(PRESET_VAL_K),
        DlssPresetOverride::PresetJ => Some(PRESET_VAL_J),
        DlssPresetOverride::PresetE => Some(PRESET_VAL_E),
    }
}

pub fn hex_to_preset(override_enabled: bool, raw_val: u32) -> DlssPresetOverride {
    if !override_enabled {
        return DlssPresetOverride::Default;
    }
    match raw_val {
        PRESET_VAL_LATEST => DlssPresetOverride::Latest,
        PRESET_VAL_K => DlssPresetOverride::PresetK,
        PRESET_VAL_J => DlssPresetOverride::PresetJ,
        PRESET_VAL_E => DlssPresetOverride::PresetE,
        _ => DlssPresetOverride::Default,
    }
}

pub fn read_game_dlss_preset(exe_name: &str) -> DlssPresetStatus {
    let Some(lib) = NvapiLib::load() else {
        return DlssPresetStatus {
            supported: false,
            preset: DlssPresetOverride::Default,
            has_driver_profile: false,
        };
    };
    let Ok(session) = DrsSession::open(&lib) else {
        return DlssPresetStatus {
            supported: false,
            preset: DlssPresetOverride::Default,
            has_driver_profile: false,
        };
    };

    let mut name_buf = [0u16; NVAPI_UNICODE_STRING_MAX];
    write_wide_buf(&mut name_buf, exe_name);
    let mut profile: *mut c_void = std::ptr::null_mut();
    let mut app = NvdrsApplicationV1::new_query();
    let found = unsafe {
        (lib.find_app_by_name)(session.handle, name_buf.as_mut_ptr(), &mut profile, &mut app)
    };
    if found != NVAPI_OK || profile.is_null() {
        return DlssPresetStatus {
            supported: true,
            preset: DlssPresetOverride::Default,
            has_driver_profile: false,
        };
    }

    let mut ov_setting = NvdrsSettingV1::new_query();
    let ov_ok = unsafe {
        (lib.get_setting)(
            session.handle,
            profile,
            SETTING_NGX_DLSS_SR_OVERRIDE,
            &mut ov_setting,
        )
    };
    let ov_enabled = ov_ok == NVAPI_OK && ov_setting.current_u32() != 0;

    let mut preset_setting = NvdrsSettingV1::new_query();
    let pr_ok = unsafe {
        (lib.get_setting)(
            session.handle,
            profile,
            SETTING_NGX_DLSS_SR_OVERRIDE_PRESET,
            &mut preset_setting,
        )
    };
    let preset = if pr_ok == NVAPI_OK {
        hex_to_preset(ov_enabled, preset_setting.current_u32())
    } else {
        DlssPresetOverride::Default
    };

    DlssPresetStatus {
        supported: true,
        preset,
        has_driver_profile: true,
    }
}

pub fn set_game_dlss_preset(
    game_name: &str,
    exe_name: &str,
    preset: DlssPresetOverride,
) -> Result<DlssPresetStatus, AppError> {
    let lib = NvapiLib::load().ok_or_else(|| {
        AppError::Validation("NVIDIA driver (nvapi64.dll) not available on this PC".into())
    })?;
    let session = DrsSession::open(&lib)
        .map_err(|code| AppError::Validation(format!("NVAPI DRS session failed ({code})")))?;

    let mut name_buf = [0u16; NVAPI_UNICODE_STRING_MAX];
    write_wide_buf(&mut name_buf, exe_name);
    let mut profile: *mut c_void = std::ptr::null_mut();
    let mut app = NvdrsApplicationV1::new_query();
    let found = unsafe {
        (lib.find_app_by_name)(session.handle, name_buf.as_mut_ptr(), &mut profile, &mut app)
    };

    if found != NVAPI_OK || profile.is_null() {
        if preset == DlssPresetOverride::Default {
            return Ok(DlssPresetStatus {
                supported: true,
                preset: DlssPresetOverride::Default,
                has_driver_profile: false,
            });
        }
        profile = lib
            .create_profile_unique(session.handle, game_name, exe_name)
            .map_err(|st| {
                AppError::Validation(format!("Failed to create NVIDIA driver profile ({st})"))
            })?;
        let mut new_app = NvdrsApplicationV1::new_create(exe_name, game_name);
        let st = unsafe { (lib.create_app)(session.handle, profile, &mut new_app) };
        if st != NVAPI_OK {
            return Err(AppError::Validation(format!(
                "Failed to link executable to NVIDIA driver profile ({st})"
            )));
        }
    }

    if let Some(preset_hex) = preset_to_hex(preset) {
        let mut ov = NvdrsSettingV1::new_dword(SETTING_NGX_DLSS_SR_OVERRIDE, 1);
        let st = unsafe { (lib.set_setting)(session.handle, profile, &mut ov) };
        if st != NVAPI_OK {
            return Err(AppError::Validation(format!(
                "Failed to enable DLSS override in NVIDIA driver ({st})"
            )));
        }
        let mut pr = NvdrsSettingV1::new_dword(SETTING_NGX_DLSS_SR_OVERRIDE_PRESET, preset_hex);
        let st = unsafe { (lib.set_setting)(session.handle, profile, &mut pr) };
        if st != NVAPI_OK {
            return Err(AppError::Validation(format!(
                "Failed to apply DLSS preset in NVIDIA driver ({st})"
            )));
        }
    } else {
        unsafe {
            let _ = (lib.delete_setting)(session.handle, profile, SETTING_NGX_DLSS_SR_OVERRIDE);
            let _ =
                (lib.delete_setting)(session.handle, profile, SETTING_NGX_DLSS_SR_OVERRIDE_PRESET);
        }
    }

    let st = unsafe { (lib.save_settings)(session.handle) };
    if st != NVAPI_OK {
        return Err(AppError::Validation(format!(
            "Failed to save NVIDIA driver settings ({st})"
        )));
    }

    Ok(DlssPresetStatus {
        supported: true,
        preset,
        has_driver_profile: true,
    })
}

pub fn mfg_to_count(mode: DlssMfgDriverOverride) -> Option<u32> {
    match mode {
        DlssMfgDriverOverride::Default => None,
        DlssMfgDriverOverride::X2 => Some(MFG_COUNT_2X),
        DlssMfgDriverOverride::X3 => Some(MFG_COUNT_3X),
        DlssMfgDriverOverride::X4 => Some(MFG_COUNT_4X),
    }
}

pub fn count_to_mfg(override_enabled: bool, raw_val: u32) -> DlssMfgDriverOverride {
    if !override_enabled {
        return DlssMfgDriverOverride::Default;
    }
    match raw_val {
        MFG_COUNT_2X => DlssMfgDriverOverride::X2,
        MFG_COUNT_3X => DlssMfgDriverOverride::X3,
        MFG_COUNT_4X => DlssMfgDriverOverride::X4,
        _ => DlssMfgDriverOverride::Default,
    }
}

pub fn read_game_dlss_mfg_override(exe_name: &str) -> DlssMfgDriverStatus {
    let Some(lib) = NvapiLib::load() else {
        return DlssMfgDriverStatus {
            supported: false,
            mode: DlssMfgDriverOverride::Default,
            has_driver_profile: false,
        };
    };
    let Ok(session) = DrsSession::open(&lib) else {
        return DlssMfgDriverStatus {
            supported: false,
            mode: DlssMfgDriverOverride::Default,
            has_driver_profile: false,
        };
    };

    let mut name_buf = [0u16; NVAPI_UNICODE_STRING_MAX];
    write_wide_buf(&mut name_buf, exe_name);
    let mut profile: *mut c_void = std::ptr::null_mut();
    let mut app = NvdrsApplicationV1::new_query();
    let found = unsafe {
        (lib.find_app_by_name)(session.handle, name_buf.as_mut_ptr(), &mut profile, &mut app)
    };
    if found != NVAPI_OK || profile.is_null() {
        return DlssMfgDriverStatus {
            supported: true,
            mode: DlssMfgDriverOverride::Default,
            has_driver_profile: false,
        };
    }

    let mut ov_setting = NvdrsSettingV1::new_query();
    let ov_ok = unsafe {
        (lib.get_setting)(
            session.handle,
            profile,
            SETTING_NGX_DLSS_FG_OVERRIDE,
            &mut ov_setting,
        )
    };
    let ov_enabled = ov_ok == NVAPI_OK && ov_setting.current_u32() != 0;

    let mut count_setting = NvdrsSettingV1::new_query();
    let cnt_ok = unsafe {
        (lib.get_setting)(
            session.handle,
            profile,
            SETTING_NGX_DLSSG_MULTI_FRAME_COUNT,
            &mut count_setting,
        )
    };
    let mode = if cnt_ok == NVAPI_OK {
        count_to_mfg(ov_enabled, count_setting.current_u32())
    } else {
        DlssMfgDriverOverride::Default
    };

    DlssMfgDriverStatus {
        supported: true,
        mode,
        has_driver_profile: true,
    }
}

pub fn set_game_dlss_mfg_override(
    game_name: &str,
    exe_name: &str,
    mode: DlssMfgDriverOverride,
) -> Result<DlssMfgDriverStatus, AppError> {
    let lib = NvapiLib::load().ok_or_else(|| {
        AppError::Validation("NVIDIA driver (nvapi64.dll) not available on this PC".into())
    })?;
    let session = DrsSession::open(&lib)
        .map_err(|code| AppError::Validation(format!("NVAPI DRS session failed ({code})")))?;

    let mut name_buf = [0u16; NVAPI_UNICODE_STRING_MAX];
    write_wide_buf(&mut name_buf, exe_name);
    let mut profile: *mut c_void = std::ptr::null_mut();
    let mut app = NvdrsApplicationV1::new_query();
    let found = unsafe {
        (lib.find_app_by_name)(session.handle, name_buf.as_mut_ptr(), &mut profile, &mut app)
    };

    if found != NVAPI_OK || profile.is_null() {
        if mode == DlssMfgDriverOverride::Default {
            return Ok(DlssMfgDriverStatus {
                supported: true,
                mode: DlssMfgDriverOverride::Default,
                has_driver_profile: false,
            });
        }
        profile = lib
            .create_profile_unique(session.handle, game_name, exe_name)
            .map_err(|st| {
                AppError::Validation(format!("Failed to create NVIDIA driver profile ({st})"))
            })?;
        let mut new_app = NvdrsApplicationV1::new_create(exe_name, game_name);
        let st = unsafe { (lib.create_app)(session.handle, profile, &mut new_app) };
        if st != NVAPI_OK {
            return Err(AppError::Validation(format!(
                "Failed to link executable to NVIDIA driver profile ({st})"
            )));
        }
    }

    if let Some(count_val) = mfg_to_count(mode) {
        let mut ov = NvdrsSettingV1::new_dword(SETTING_NGX_DLSS_FG_OVERRIDE, 1);
        let st = unsafe { (lib.set_setting)(session.handle, profile, &mut ov) };
        if st != NVAPI_OK {
            return Err(AppError::Validation(format!(
                "Failed to enable DLSS-FG override in NVIDIA driver ({st})"
            )));
        }
        let mut cnt = NvdrsSettingV1::new_dword(SETTING_NGX_DLSSG_MULTI_FRAME_COUNT, count_val);
        let st = unsafe { (lib.set_setting)(session.handle, profile, &mut cnt) };
        if st != NVAPI_OK {
            return Err(AppError::Validation(format!(
                "Failed to set DLSS Multi-Frame count in NVIDIA driver ({st})"
            )));
        }
    } else {
        unsafe {
            let _ = (lib.delete_setting)(session.handle, profile, SETTING_NGX_DLSS_FG_OVERRIDE);
            let _ = (lib.delete_setting)(
                session.handle,
                profile,
                SETTING_NGX_DLSSG_MULTI_FRAME_COUNT,
            );
        }
    }

    let st = unsafe { (lib.save_settings)(session.handle) };
    if st != NVAPI_OK {
        return Err(AppError::Validation(format!(
            "Failed to save NVIDIA driver settings ({st})"
        )));
    }

    Ok(DlssMfgDriverStatus {
        supported: true,
        mode,
        has_driver_profile: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struct_sizes_match_official_nvapi_abi() {
        assert_eq!(size_of::<NvdrsBinarySetting>(), 4100);
        assert_eq!(size_of::<NvdrsSettingV1>(), 12320);
        assert_eq!(preset_to_hex(DlssPresetOverride::PresetK), Some(0x0000_000B));
        assert_eq!(preset_to_hex(DlssPresetOverride::Latest), Some(0x00FF_FFFF));
        assert_eq!(
            hex_to_preset(true, 0x0000_000B),
            DlssPresetOverride::PresetK
        );
        assert_eq!(
            hex_to_preset(false, 0x0000_000B),
            DlssPresetOverride::Default
        );
        assert_eq!(mfg_to_count(DlssMfgDriverOverride::Default), None);
        assert_eq!(mfg_to_count(DlssMfgDriverOverride::X2), Some(0x0000_0001));
        assert_eq!(mfg_to_count(DlssMfgDriverOverride::X3), Some(0x0000_0002));
        assert_eq!(mfg_to_count(DlssMfgDriverOverride::X4), Some(0x0000_0003));
        assert_eq!(count_to_mfg(true, 0x0000_0001), DlssMfgDriverOverride::X2);
        assert_eq!(count_to_mfg(true, 0x0000_0002), DlssMfgDriverOverride::X3);
        assert_eq!(count_to_mfg(true, 0x0000_0003), DlssMfgDriverOverride::X4);
        assert_eq!(
            count_to_mfg(false, 0x0000_0003),
            DlssMfgDriverOverride::Default
        );
    }

    #[test]
    fn live_nvapi_base_profile_query_succeeds_without_struct_mismatch() {
        let Some(lib) = NvapiLib::load() else {
            // Non-NVIDIA host: acceptable skip
            return;
        };
        let session = DrsSession::open(&lib).expect("DRS session should open on NVIDIA host");
        let mut base: *mut c_void = std::ptr::null_mut();
        let st = unsafe { (lib.get_base_profile)(session.handle, &mut base) };
        assert_eq!(st, NVAPI_OK);
        assert!(!base.is_null());

        let mut query = NvdrsSettingV1::new_query();
        let st = unsafe {
            (lib.get_setting)(
                session.handle,
                base,
                SETTING_NGX_DLSS_SR_OVERRIDE_PRESET,
                &mut query,
            )
        };
        // -9 is NVAPI_INCOMPATIBLE_STRUCT_VERSION; any valid query returns 0 or -160 (NOT_FOUND)
        assert_ne!(st, -9, "NVDRS_SETTING_V1 ABI version mismatch!");
    }
}
