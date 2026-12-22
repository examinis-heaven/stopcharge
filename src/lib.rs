use std::ffi::{c_void, OsStr};
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

pub const MIN_LIMIT: u8 = 60;
pub const MAX_LIMIT: u8 = 100;
pub const MIN_START_LIMIT: u8 = 20;
pub const MAX_START_LIMIT: u8 = 95;
pub const DEFAULT_START_LIMIT: u8 = 50;

pub const APP_CLASS_NAME: &str = "StopChargeAsusGuiClass";
pub const APP_WINDOW_TITLE: &str = "StopCharge ASUS - Batas Cas Baterai";

pub const WM_APP_SHOW: u32 = 0x8000 + 1;
pub const WM_APP_RELOAD: u32 = 0x8000 + 2;
pub const WM_APP_QUIT: u32 = 0x8000 + 3;

const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_SHARE_READ: u32 = 0x0000_0001;
const FILE_SHARE_WRITE: u32 = 0x0000_0002;
const OPEN_EXISTING: u32 = 3;
const INVALID_HANDLE_VALUE: isize = -1;

// ASUS ATKACPI constants
const IOCTL_ATKACPI_CONTROL: u32 = 0x0022_240C;
const METHOD_DEVS: u32 = 0x5356_4544; // 'DEVS'
const DEVID_BATTERY_LIMIT: u32 = 0x0012_0057;

// Registry constants
const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as isize;
const KEY_READ: u32 = 0x0002_0019;
const KEY_SET_VALUE: u32 = 0x0002;
const REG_SZ: u32 = 1;
const ERROR_SUCCESS: i32 = 0;
const ERROR_FILE_NOT_FOUND: i32 = 2;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE_NAME: &str = "StopChargeASUS";

// Service Control Manager constants (read-only query, no Admin required)
const SC_MANAGER_CONNECT: u32 = 0x0001;
const SERVICE_QUERY_STATUS: u32 = 0x0004;
const SERVICE_RUNNING: u32 = 0x0000_0004;

#[repr(C)]
struct ServiceStatus {
    dw_service_type: u32,
    dw_current_state: u32,
    dw_controls_accepted: u32,
    dw_win32_exit_code: u32,
    dw_service_specific_exit_code: u32,
    dw_check_point: u32,
    dw_wait_hint: u32,
}

// Battery Class Driver IOCTLs
const DIGCF_PRESENT: u32 = 0x0000_0002;
const DIGCF_DEVICEINTERFACE: u32 = 0x0000_0010;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x0000_0080;
const IOCTL_BATTERY_QUERY_TAG: u32 = 0x0029_4040;
const IOCTL_BATTERY_QUERY_INFORMATION: u32 = 0x0029_4044;
const IOCTL_BATTERY_QUERY_STATUS: u32 = 0x0029_404C;
const BATTERY_UNKNOWN_VOLTAGE: u32 = 0xFFFF_FFFF;
const BATTERY_UNKNOWN_RATE: i32 = i32::MIN; // 0x80000000

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const GUID_DEVCLASS_BATTERY: Guid = Guid {
    data1: 0x7263_1E54,
    data2: 0x78A4,
    data3: 0x11D0,
    data4: [0xBC, 0xF7, 0x00, 0xAA, 0x00, 0xB7, 0xB3, 0x2A],
};

#[repr(C)]
struct SpDeviceInterfaceData {
    cb_size: u32,
    interface_class_guid: Guid,
    flags: u32,
    reserved: usize,
}

#[link(name = "setupapi")]
extern "system" {
    fn SetupDiGetClassDevsW(
        ClassGuid: *const Guid,
        Enumerator: *const u16,
        hwndParent: isize,
        Flags: u32,
    ) -> isize;
    fn SetupDiEnumDeviceInterfaces(
        DeviceInfoSet: isize,
        DeviceInfoData: *const c_void,
        InterfaceClassGuid: *const Guid,
        MemberIndex: u32,
        DeviceInterfaceData: *mut SpDeviceInterfaceData,
    ) -> i32;
    fn SetupDiGetDeviceInterfaceDetailW(
        DeviceInfoSet: isize,
        DeviceInterfaceData: *const SpDeviceInterfaceData,
        DeviceInterfaceDetailData: *mut c_void,
        DeviceInterfaceDetailDataSize: u32,
        RequiredSize: *mut u32,
        DeviceInfoData: *mut c_void,
    ) -> i32;
    fn SetupDiDestroyDeviceInfoList(DeviceInfoSet: isize) -> i32;
}

#[repr(C)]
struct SystemTime {
    w_year: u16,
    w_month: u16,
    w_day_of_week: u16,
    w_day: u16,
    w_hour: u16,
    w_minute: u16,
    w_second: u16,
    w_milliseconds: u16,
}

#[repr(C)]
struct SystemPowerStatus {
    ac_line_status: u8,
    battery_flag: u8,
    battery_life_percent: u8,
    system_status_flag: u8,
    battery_life_time: u32,
    battery_full_life_time: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(
        lpFileName: *const u16,
        dwDesiredAccess: u32,
        dwShareMode: u32,
        lpSecurityAttributes: *const c_void,
        dwCreationDisposition: u32,
        dwFlagsAndAttributes: u32,
        hTemplateFile: isize,
    ) -> isize;

    fn DeviceIoControl(
        hDevice: isize,
        dwIoControlCode: u32,
        lpInBuffer: *const c_void,
        nInBufferSize: u32,
        lpOutBuffer: *mut c_void,
        nOutBufferSize: u32,
        lpBytesReturned: *mut u32,
        lpOverlapped: *mut c_void,
    ) -> i32;

    fn CloseHandle(hObject: isize) -> i32;
    fn GetLastError() -> u32;
    fn GetSystemPowerStatus(lpSystemPowerStatus: *mut SystemPowerStatus) -> i32;
    fn GetLocalTime(lpSystemTime: *mut SystemTime);
}

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        hKey: isize,
        lpSubKey: *const u16,
        ulOptions: u32,
        samDesired: u32,
        phkResult: *mut isize,
    ) -> i32;

    fn RegCreateKeyExW(
        hKey: isize,
        lpSubKey: *const u16,
        Reserved: u32,
        lpClass: *const u16,
        dwOptions: u32,
        samDesired: u32,
        lpSecurityAttributes: *const c_void,
        phkResult: *mut isize,
        lpdwDisposition: *mut u32,
    ) -> i32;

    fn RegSetValueExW(
        hKey: isize,
        lpValueName: *const u16,
        Reserved: u32,
        dwType: u32,
        lpData: *const u8,
        cbData: u32,
    ) -> i32;

    fn RegQueryValueExW(
        hKey: isize,
        lpValueName: *const u16,
        lpReserved: *const u32,
        lpType: *mut u32,
        lpData: *mut u8,
        lpcbData: *mut u32,
    ) -> i32;

    fn RegDeleteValueW(hKey: isize, lpValueName: *const u16) -> i32;
    fn RegCloseKey(hKey: isize) -> i32;

    fn OpenSCManagerW(
        lpMachineName: *const u16,
        lpDatabaseName: *const u16,
        dwDesiredAccess: u32,
    ) -> isize;
    fn OpenServiceW(
        hSCManager: isize,
        lpServiceName: *const u16,
        dwDesiredAccess: u32,
    ) -> isize;
    fn QueryServiceStatus(hService: isize, lpServiceStatus: *mut ServiceStatus) -> i32;
    fn CloseServiceHandle(hSCObject: isize) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> isize;
    fn PostMessageW(hWnd: isize, Msg: u32, wParam: usize, lParam: isize) -> i32;
}

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

#[derive(Debug, Clone, Copy)]
pub struct BatteryStatus {
    pub percent: u8,
    pub ac_connected: bool,
    pub is_charging: bool,
}

impl BatteryStatus {
    pub fn state_text(&self) -> &'static str {
        if !self.ac_connected {
            "Menggunakan Baterai"
        } else if self.is_charging {
            "Sedang Mengisi Daya (Charging)"
        } else {
            "Charger Terhubung (Berhenti Cas)"
        }
    }
}

#[derive(Debug, Clone)]
pub struct BatteryDetails {
    pub chemistry: String,
    pub designed_mwh: u32,
    pub full_charged_mwh: u32,
    pub current_mwh: u32,
    pub voltage_mv: Option<u32>,
    pub rate_mw: Option<i32>,
    pub cycle_count: u32,
}

impl BatteryDetails {
    pub fn health_percent(&self) -> f32 {
        if self.designed_mwh == 0 {
            return 0.0;
        }
        ((self.full_charged_mwh as f32 / self.designed_mwh as f32) * 100.0).clamp(0.0, 100.0)
    }

    pub fn wear_percent(&self) -> f32 {
        (100.0 - self.health_percent()).clamp(0.0, 100.0)
    }

    pub fn health_label(&self) -> &'static str {
        let h = self.health_percent();
        if h >= 85.0 {
            "Sangat Baik"
        } else if h >= 70.0 {
            "Baik"
        } else if h >= 50.0 {
            "Menurun"
        } else {
            "Perlu Perhatian"
        }
    }
}

/// Membaca detail & kesehatan baterai langsung dari Windows Battery Class Driver (tanpa perlu Admin).
pub fn get_battery_details() -> Option<BatteryDetails> {
    let hdev = unsafe {
        SetupDiGetClassDevsW(
            &GUID_DEVCLASS_BATTERY,
            std::ptr::null(),
            0,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    };
    if hdev == INVALID_HANDLE_VALUE || hdev == 0 {
        return None;
    }

    let result = (|| -> Option<BatteryDetails> {
        let mut did = SpDeviceInterfaceData {
            cb_size: std::mem::size_of::<SpDeviceInterfaceData>() as u32,
            interface_class_guid: Guid {
                data1: 0,
                data2: 0,
                data3: 0,
                data4: [0; 8],
            },
            flags: 0,
            reserved: 0,
        };

        let ok = unsafe {
            SetupDiEnumDeviceInterfaces(hdev, std::ptr::null(), &GUID_DEVCLASS_BATTERY, 0, &mut did)
        };
        if ok == 0 {
            return None;
        }

        let mut req_size: u32 = 0;
        unsafe {
            SetupDiGetDeviceInterfaceDetailW(
                hdev,
                &did,
                std::ptr::null_mut(),
                0,
                &mut req_size,
                std::ptr::null_mut(),
            );
        }
        if req_size < 8 {
            return None;
        }

        let mut detail_buf = vec![0u8; req_size as usize];
        // On 64-bit Windows, SP_DEVICE_INTERFACE_DETAIL_DATA_W.cbSize is 8
        let cb_size: u32 = if std::mem::size_of::<usize>() == 8 { 8 } else { 6 };
        detail_buf[0..4].copy_from_slice(&cb_size.to_le_bytes());

        let ok2 = unsafe {
            SetupDiGetDeviceInterfaceDetailW(
                hdev,
                &did,
                detail_buf.as_mut_ptr() as *mut c_void,
                req_size,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if ok2 == 0 {
            return None;
        }

        let path_ptr = unsafe { detail_buf.as_ptr().add(4) as *const u16 };
        let handle = unsafe {
            CreateFileW(
                path_ptr,
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                0,
            )
        };
        if handle == INVALID_HANDLE_VALUE || handle == 0 {
            return None;
        }

        let info = (|| -> Option<BatteryDetails> {
            let wait_timeout: u32 = 0;
            let mut tag: u32 = 0;
            let mut bytes_ret: u32 = 0;
            let ok_tag = unsafe {
                DeviceIoControl(
                    handle,
                    IOCTL_BATTERY_QUERY_TAG,
                    &wait_timeout as *const u32 as *const c_void,
                    4,
                    &mut tag as *mut u32 as *mut c_void,
                    4,
                    &mut bytes_ret,
                    std::ptr::null_mut(),
                )
            };
            if ok_tag == 0 || tag == 0 {
                return None;
            }

            // BATTERY_QUERY_INFORMATION: [BatteryTag, InformationLevel(0=BatteryInformation), AtRate(0)]
            let mut bqi = [0u8; 12];
            bqi[0..4].copy_from_slice(&tag.to_le_bytes());
            let mut bi = [0u8; 64];
            let ok_info = unsafe {
                DeviceIoControl(
                    handle,
                    IOCTL_BATTERY_QUERY_INFORMATION,
                    bqi.as_ptr() as *const c_void,
                    bqi.len() as u32,
                    bi.as_mut_ptr() as *mut c_void,
                    bi.len() as u32,
                    &mut bytes_ret,
                    std::ptr::null_mut(),
                )
            };
            if ok_info == 0 || bytes_ret < 36 {
                return None;
            }

            let chem_raw = &bi[8..12];
            let chemistry: String = chem_raw
                .iter()
                .copied()
                .filter(|b| b.is_ascii_graphic())
                .map(|b| b as char)
                .collect();
            let designed_mwh = u32::from_le_bytes([bi[12], bi[13], bi[14], bi[15]]);
            let full_charged_mwh = u32::from_le_bytes([bi[16], bi[17], bi[18], bi[19]]);
            let cycle_count = u32::from_le_bytes([bi[32], bi[33], bi[34], bi[35]]);

            // BATTERY_WAIT_STATUS (20 bytes): [BatteryTag, Timeout, PowerState, LowCap, HighCap]
            let mut bws = [0u8; 20];
            bws[0..4].copy_from_slice(&tag.to_le_bytes());
            let mut bs = [0u8; 16];
            let ok_status = unsafe {
                DeviceIoControl(
                    handle,
                    IOCTL_BATTERY_QUERY_STATUS,
                    bws.as_ptr() as *const c_void,
                    bws.len() as u32,
                    bs.as_mut_ptr() as *mut c_void,
                    bs.len() as u32,
                    &mut bytes_ret,
                    std::ptr::null_mut(),
                )
            };

            let (current_mwh, voltage_mv, rate_mw) = if ok_status != 0 && bytes_ret >= 16 {
                let cap = u32::from_le_bytes([bs[4], bs[5], bs[6], bs[7]]);
                let volt = u32::from_le_bytes([bs[8], bs[9], bs[10], bs[11]]);
                let rate = i32::from_le_bytes([bs[12], bs[13], bs[14], bs[15]]);
                (
                    cap,
                    if volt == BATTERY_UNKNOWN_VOLTAGE || volt == 0 {
                        None
                    } else {
                        Some(volt)
                    },
                    if rate == BATTERY_UNKNOWN_RATE {
                        None
                    } else {
                        Some(rate)
                    },
                )
            } else {
                (0, None, None)
            };

            Some(BatteryDetails {
                chemistry: if chemistry.is_empty() {
                    "Li-Ion".to_string()
                } else {
                    chemistry
                },
                designed_mwh,
                full_charged_mwh,
                current_mwh,
                voltage_mv,
                rate_mw,
                cycle_count,
            })
        })();

        unsafe {
            CloseHandle(handle);
        }
        info
    })();

    unsafe {
        SetupDiDestroyDeviceInfoList(hdev);
    }
    result
}

pub fn get_battery_status() -> Result<BatteryStatus, String> {
    let mut raw = SystemPowerStatus {
        ac_line_status: 0,
        battery_flag: 0,
        battery_life_percent: 0,
        system_status_flag: 0,
        battery_life_time: 0,
        battery_full_life_time: 0,
    };

    let ok = unsafe { GetSystemPowerStatus(&mut raw) };
    if ok == 0 {
        let err = unsafe { GetLastError() };
        return Err(format!("Gagal membaca status baterai (Win32 error {err})"));
    }

    let percent = if raw.battery_life_percent > 100 {
        0
    } else {
        raw.battery_life_percent
    };

    Ok(BatteryStatus {
        percent,
        ac_connected: raw.ac_line_status == 1,
        is_charging: (raw.battery_flag & 0x08) != 0,
    })
}

pub fn is_atkacpi_available() -> bool {
    let path = to_wide(r"\\.\ATKACPI");
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            0,
        )
    };
    if handle == INVALID_HANDLE_VALUE || handle == 0 {
        return false;
    }
    unsafe {
        CloseHandle(handle);
    }
    true
}

/// Mengirim perintah batas cas ke ASUS Embedded Controller melalui \\.\ATKACPI.
pub fn set_charge_limit(limit: u8) -> Result<u32, String> {
    if !(MIN_LIMIT..=MAX_LIMIT).contains(&limit) {
        return Err(format!(
            "Batas cas harus antara {MIN_LIMIT}% dan {MAX_LIMIT}%."
        ));
    }

    let path = to_wide(r"\\.\ATKACPI");
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            0,
        )
    };

    if handle == INVALID_HANDLE_VALUE || handle == 0 {
        let err = unsafe { GetLastError() };
        return Err(format!(
            "Gagal membuka \\\\.\\ATKACPI (Win32 error {err}). Pastikan driver ASUS System Control Interface aktif."
        ));
    }

    let mut in_buf = [0u8; 16];
    in_buf[0..4].copy_from_slice(&METHOD_DEVS.to_le_bytes());
    in_buf[4..8].copy_from_slice(&8u32.to_le_bytes());
    in_buf[8..12].copy_from_slice(&DEVID_BATTERY_LIMIT.to_le_bytes());
    in_buf[12..16].copy_from_slice(&(limit as u32).to_le_bytes());

    let mut out_buf = [0u8; 16];
    let mut bytes_returned: u32 = 0;

    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_ATKACPI_CONTROL,
            in_buf.as_ptr() as *const c_void,
            in_buf.len() as u32,
            out_buf.as_mut_ptr() as *mut c_void,
            out_buf.len() as u32,
            &mut bytes_returned,
            std::ptr::null_mut(),
        )
    };

    let err = if ok == 0 {
        unsafe { GetLastError() }
    } else {
        0
    };

    unsafe {
        CloseHandle(handle);
    }

    if ok == 0 {
        return Err(format!("DeviceIoControl ATKACPI gagal (Win32 error {err})."));
    }

    let code = u32::from_le_bytes([out_buf[0], out_buf[1], out_buf[2], out_buf[3]]);
    Ok(code)
}

/// Mengecek apakah layanan bawaan ASUSOptimization sedang berjalan
/// (layanan ini menimpa batas cas EC kembali ke 100% setiap beberapa detik).
pub fn is_asus_optimization_running() -> bool {
    let scm = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT) };
    if scm == 0 {
        return false;
    }
    let name = to_wide("ASUSOptimization");
    let svc = unsafe { OpenServiceW(scm, name.as_ptr(), SERVICE_QUERY_STATUS) };
    let mut running = false;
    if svc != 0 {
        let mut status = ServiceStatus {
            dw_service_type: 0,
            dw_current_state: 0,
            dw_controls_accepted: 0,
            dw_win32_exit_code: 0,
            dw_service_specific_exit_code: 0,
            dw_check_point: 0,
            dw_wait_hint: 0,
        };
        if unsafe { QueryServiceStatus(svc, &mut status) } != 0 {
            running = status.dw_current_state == SERVICE_RUNNING;
        }
        unsafe {
            CloseServiceHandle(svc);
        }
    }
    unsafe {
        CloseServiceHandle(scm);
    }
    running
}

/// Fungsi murni untuk menghitung keputusan hysteresis batas cas (stop & start).
///
/// Mengembalikan `(ec_limit, new_holding_stop)`:
/// - Saat baterai mencapai `>= stop_limit`, masuk mode tahan (`holding_stop = true`) dan kirim perintah stop ke EC.
/// - Selama masih `holding_stop = true`, cas tetap ditahan sampai baterai turun **di bawah** `start_limit` (`pct < start_limit`).
/// - Saat `pct < start_limit`, keluar dari mode tahan (`holding_stop = false`) dan kirim `100` agar cas aktif kembali sampai `stop_limit`.
pub fn compute_hysteresis_action(
    pct: u8,
    stop_limit: u8,
    start_limit: u8,
    currently_holding_stop: bool,
) -> (u8, bool) {
    let stop = stop_limit.clamp(MIN_LIMIT, MAX_LIMIT);
    if stop >= 100 {
        return (100, false);
    }

    let max_allowed_start = stop.saturating_sub(5).max(MIN_START_LIMIT);
    let start = start_limit.clamp(MIN_START_LIMIT, max_allowed_start);

    // Tentukan nilai stop EC teraman yang masih menahan cas di level baterai saat ini.
    // BIOS ASUS TUF mendukung nilai native 60 dan 80 untuk menghentikan cas.
    let ec_stop_val = |current_pct: u8, target_stop: u8| -> u8 {
        if current_pct >= 80 && target_stop >= 80 {
            80
        } else {
            60
        }
    };

    if pct >= stop {
        (ec_stop_val(pct, stop), true)
    } else if pct < start {
        (100, false)
    } else if currently_holding_stop {
        (ec_stop_val(pct, stop), true)
    } else {
        (100, false)
    }
}

/// Menerapkan batas cas hysteresis (stop di `stop_limit`, mulai cas lagi jika `< start_limit`).
/// Mengembalikan `Ok((ec_val_sent, holding_changed))`.
pub fn enforce_smart_charge_limit(
    stop_limit: u8,
    start_limit: u8,
    currently_holding_stop: &mut bool,
) -> Result<(u8, bool), String> {
    let stop = stop_limit.clamp(MIN_LIMIT, MAX_LIMIT);
    if stop >= 100 {
        let changed = *currently_holding_stop;
        *currently_holding_stop = false;
        set_charge_limit(100)?;
        return Ok((100, changed));
    }

    let pct = get_battery_status().map(|b| b.percent).unwrap_or(0);
    let (ec_val, next_holding) =
        compute_hysteresis_action(pct, stop, start_limit, *currently_holding_stop);
    let changed = next_holding != *currently_holding_stop;
    *currently_holding_stop = next_holding;

    set_charge_limit(ec_val)?;
    Ok((ec_val, changed))
}

#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub enabled: bool,
    pub limit: u8,
    pub start_limit: u8,
    pub holding_stop: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            limit: 90,
            start_limit: DEFAULT_START_LIMIT,
            holding_stop: false,
        }
    }
}

pub fn config_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("StopCharge");
        let _ = fs::create_dir_all(&dir);
        return dir.join("config.ini");
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("config.ini")))
        .unwrap_or_else(|| PathBuf::from("config.ini"))
}

pub fn load_config() -> Config {
    let mut cfg = Config::default();
    let path = config_path();
    let Ok(content) = fs::read_to_string(path) else {
        return cfg;
    };

    for line in content.lines() {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            match k.trim() {
                "enabled" => cfg.enabled = v.trim().eq_ignore_ascii_case("true"),
                "limit" => {
                    if let Ok(val) = v.trim().parse::<u8>() {
                        cfg.limit = val.clamp(MIN_LIMIT, MAX_LIMIT);
                    }
                }
                "start_limit" => {
                    if let Ok(val) = v.trim().parse::<u8>() {
                        cfg.start_limit = val.clamp(MIN_START_LIMIT, MAX_START_LIMIT);
                    }
                }
                "holding_stop" => cfg.holding_stop = v.trim().eq_ignore_ascii_case("true"),
                _ => {}
            }
        }
    }
    let max_start = cfg.limit.saturating_sub(5).max(MIN_START_LIMIT);
    cfg.start_limit = cfg.start_limit.clamp(MIN_START_LIMIT, max_start);
    cfg
}

pub fn save_config(cfg: &Config) -> Result<(), String> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Gagal membuat folder konfigurasi: {e}"))?;
    }
    let limit = cfg.limit.clamp(MIN_LIMIT, MAX_LIMIT);
    let max_start = limit.saturating_sub(5).max(MIN_START_LIMIT);
    let start_limit = cfg.start_limit.clamp(MIN_START_LIMIT, max_start);
    let content = format!(
        "enabled={}\nlimit={}\nstart_limit={}\nholding_stop={}\n",
        if cfg.enabled { "true" } else { "false" },
        limit,
        start_limit,
        if cfg.holding_stop { "true" } else { "false" },
    );
    fs::write(&path, content).map_err(|e| format!("Gagal menyimpan konfigurasi: {e}"))
}

pub fn today_date_string() -> String {
    let mut st = SystemTime {
        w_year: 0,
        w_month: 0,
        w_day_of_week: 0,
        w_day: 0,
        w_hour: 0,
        w_minute: 0,
        w_second: 0,
        w_milliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    format!("{:04}-{:02}-{:02}", st.w_year, st.w_month, st.w_day)
}

#[derive(Debug, Clone, PartialEq)]
pub struct HealthRecord {
    pub date: String,
    pub designed_mwh: u32,
    pub full_mwh: u32,
    pub health_pct: f32,
    pub wear_pct: f32,
    pub cycle_count: u32,
}

pub fn health_history_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("StopCharge");
        let _ = fs::create_dir_all(&dir);
        return dir.join("health_history.csv");
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("health_history.csv")))
        .unwrap_or_else(|| PathBuf::from("health_history.csv"))
}

pub fn parse_health_csv(content: &str) -> Vec<HealthRecord> {
    let mut records = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("date,") {
            continue;
        }
        let parts: Vec<&str> = trimmed.split(',').collect();
        if parts.len() < 5 {
            continue;
        }
        let date = parts[0].trim().to_string();
        let Ok(designed_mwh) = parts[1].trim().parse::<u32>() else { continue; };
        let Ok(full_mwh) = parts[2].trim().parse::<u32>() else { continue; };
        let Ok(health_pct) = parts[3].trim().parse::<f32>() else { continue; };
        let Ok(wear_pct) = parts[4].trim().parse::<f32>() else { continue; };
        let cycle_count = parts
            .get(5)
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        records.push(HealthRecord {
            date,
            designed_mwh,
            full_mwh,
            health_pct,
            wear_pct,
            cycle_count,
        });
    }
    records.sort_by(|a, b| a.date.cmp(&b.date));
    records
}

pub fn format_health_csv(records: &[HealthRecord]) -> String {
    let mut out = String::from("date,designed_mwh,full_mwh,health_pct,wear_pct,cycle_count\n");
    for r in records {
        out.push_str(&format!(
            "{},{},{},{:.1},{:.1},{}\n",
            r.date, r.designed_mwh, r.full_mwh, r.health_pct, r.wear_pct, r.cycle_count
        ));
    }
    out
}

pub fn load_health_history() -> Vec<HealthRecord> {
    let path = health_history_path();
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_health_csv(&content)
}

/// Mencatat snapshot kesehatan baterai harian ke `health_history.csv`.
/// Mengembalikan `Ok(true)` jika ada baris baru ditambahkan atau data hari ini diperbarui.
pub fn record_health_snapshot(details: &BatteryDetails, force: bool) -> Result<bool, String> {
    if details.designed_mwh == 0 || details.full_charged_mwh == 0 {
        return Ok(false);
    }

    let today = today_date_string();
    let mut records = load_health_history();
    let entry = HealthRecord {
        date: today.clone(),
        designed_mwh: details.designed_mwh,
        full_mwh: details.full_charged_mwh,
        health_pct: (details.health_percent() * 10.0).round() / 10.0,
        wear_pct: (details.wear_percent() * 10.0).round() / 10.0,
        cycle_count: details.cycle_count,
    };

    let changed = if let Some(existing) = records.iter_mut().find(|r| r.date == today) {
        if force || existing.full_mwh != entry.full_mwh || existing.cycle_count != entry.cycle_count {
            *existing = entry;
            true
        } else {
            false
        }
    } else {
        records.push(entry);
        true
    };

    if changed {
        records.sort_by(|a, b| a.date.cmp(&b.date));
        // Keep last 365 days max to stay compact
        if records.len() > 365 {
            let drain = records.len() - 365;
            records.drain(0..drain);
        }
        let path = health_history_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Gagal membuat folder riwayat: {e}"))?;
        }
        fs::write(&path, format_health_csv(&records))
            .map_err(|e| format!("Gagal menyimpan riwayat kesehatan: {e}"))?;
    }

    Ok(changed)
}

#[derive(Debug, Clone)]
pub struct CalibrationState {
    pub active: bool,
    /// 0 = tidak aktif, 1 = isi 100%, 2 = tahan 100% (~15-30 mnt), 3 = pakai turun <=15%, 4 = isi ulang 100%
    pub step: u8,
    pub last_calibrated_date: String,
    pub saved_enabled: bool,
    pub saved_limit: u8,
    pub saved_start_limit: u8,
}

impl Default for CalibrationState {
    fn default() -> Self {
        Self {
            active: false,
            step: 0,
            last_calibrated_date: String::new(),
            saved_enabled: true,
            saved_limit: 80,
            saved_start_limit: DEFAULT_START_LIMIT,
        }
    }
}

pub fn calibration_state_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("StopCharge");
        let _ = fs::create_dir_all(&dir);
        return dir.join("calibration.ini");
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("calibration.ini")))
        .unwrap_or_else(|| PathBuf::from("calibration.ini"))
}

pub fn load_calibration_state() -> CalibrationState {
    let mut cal = CalibrationState::default();
    let path = calibration_state_path();
    let Ok(content) = fs::read_to_string(path) else {
        return cal;
    };
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            match k.trim() {
                "active" => cal.active = v.trim().eq_ignore_ascii_case("true"),
                "step" => {
                    if let Ok(s) = v.trim().parse::<u8>() {
                        cal.step = s.min(4);
                    }
                }
                "last_calibrated_date" => cal.last_calibrated_date = v.trim().to_string(),
                "saved_enabled" => cal.saved_enabled = v.trim().eq_ignore_ascii_case("true"),
                "saved_limit" => {
                    if let Ok(l) = v.trim().parse::<u8>() {
                        cal.saved_limit = l.clamp(MIN_LIMIT, MAX_LIMIT);
                    }
                }
                "saved_start_limit" => {
                    if let Ok(s) = v.trim().parse::<u8>() {
                        cal.saved_start_limit = s.clamp(MIN_START_LIMIT, MAX_START_LIMIT);
                    }
                }
                _ => {}
            }
        }
    }
    cal
}

pub fn save_calibration_state(cal: &CalibrationState) -> Result<(), String> {
    let path = calibration_state_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Gagal membuat folder kalibrasi: {e}"))?;
    }
    let content = format!(
        "active={}\nstep={}\nlast_calibrated_date={}\nsaved_enabled={}\nsaved_limit={}\nsaved_start_limit={}\n",
        if cal.active { "true" } else { "false" },
        cal.step.min(4),
        cal.last_calibrated_date,
        if cal.saved_enabled { "true" } else { "false" },
        cal.saved_limit.clamp(MIN_LIMIT, MAX_LIMIT),
        cal.saved_start_limit.clamp(MIN_START_LIMIT, MAX_START_LIMIT),
    );
    fs::write(&path, content).map_err(|e| format!("Gagal menyimpan status kalibrasi: {e}"))
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let exe_path = std::env::current_exe()
        .map_err(|e| format!("Gagal mendapatkan lokasi executable: {e}"))?;
    let subkey = to_wide(RUN_SUBKEY);
    let val_name = to_wide(RUN_VALUE_NAME);
    let mut hkey: isize = 0;

    let res = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        )
    };
    if res != ERROR_SUCCESS {
        return Err(format!("Gagal membuka Registry Startup (error {res})."));
    }

    let op_res = if enabled {
        let cmd = format!("\"{}\" --background", exe_path.display());
        let wide_cmd = to_wide(&cmd);
        let byte_len = (wide_cmd.len() * 2) as u32;
        unsafe {
            RegSetValueExW(
                hkey,
                val_name.as_ptr(),
                0,
                REG_SZ,
                wide_cmd.as_ptr() as *const u8,
                byte_len,
            )
        }
    } else {
        let r = unsafe { RegDeleteValueW(hkey, val_name.as_ptr()) };
        if r == ERROR_FILE_NOT_FOUND {
            ERROR_SUCCESS
        } else {
            r
        }
    };

    unsafe {
        RegCloseKey(hkey);
    }

    if op_res != ERROR_SUCCESS {
        return Err(format!("Gagal memperbarui Registry Startup (error {op_res})."));
    }
    Ok(())
}

pub fn is_autostart_enabled() -> bool {
    let subkey = to_wide(RUN_SUBKEY);
    let val_name = to_wide(RUN_VALUE_NAME);
    let mut hkey: isize = 0;

    let res = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if res != ERROR_SUCCESS {
        return false;
    }

    let mut data_type: u32 = 0;
    let mut data_len: u32 = 0;
    let q = unsafe {
        RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null(),
            &mut data_type,
            std::ptr::null_mut(),
            &mut data_len,
        )
    };

    unsafe {
        RegCloseKey(hkey);
    }

    q == ERROR_SUCCESS && data_len > 0
}

pub fn find_app_window() -> Option<isize> {
    let class = to_wide(APP_CLASS_NAME);
    let hwnd = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    if hwnd == 0 {
        None
    } else {
        Some(hwnd)
    }
}

pub fn focus_existing_app() -> bool {
    if let Some(hwnd) = find_app_window() {
        unsafe { PostMessageW(hwnd, WM_APP_SHOW, 0, 0) != 0 }
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_battery_details_on_laptop() {
        let details = get_battery_details().expect("battery details should be available");
        println!("BatteryDetails: {details:?}, health={:.1}%", details.health_percent());
        assert!(details.designed_mwh > 0);
        assert!(details.full_charged_mwh > 0);
    }

    #[test]
    fn hysteresis_90_stop_50_start() {
        // Charging up from 45% -> 89%
        assert_eq!(compute_hysteresis_action(45, 90, 50, false), (100, false));
        assert_eq!(compute_hysteresis_action(50, 90, 50, false), (100, false));
        assert_eq!(compute_hysteresis_action(89, 90, 50, false), (100, false));

        // Hits 90% -> stop charging
        assert_eq!(compute_hysteresis_action(90, 90, 50, false), (80, true));

        // Drops from 90% down to 50% -> keep stopped!
        assert_eq!(compute_hysteresis_action(85, 90, 50, true), (80, true));
        assert_eq!(compute_hysteresis_action(79, 90, 50, true), (60, true));
        assert_eq!(compute_hysteresis_action(55, 90, 50, true), (60, true));
        assert_eq!(compute_hysteresis_action(50, 90, 50, true), (60, true));

        // Drops below 50% (49%) -> resume charging!
        assert_eq!(compute_hysteresis_action(49, 90, 50, true), (100, false));

        // Climbs back up -> keep charging until 90%
        assert_eq!(compute_hysteresis_action(55, 90, 50, false), (100, false));
        assert_eq!(compute_hysteresis_action(89, 90, 50, false), (100, false));
        assert_eq!(compute_hysteresis_action(90, 90, 50, false), (80, true));

        // Stop = 100% -> always charge
        assert_eq!(compute_hysteresis_action(95, 100, 50, true), (100, false));
    }

    #[test]
    fn health_csv_round_trip() {
        let sample = vec![
            HealthRecord {
                date: "2026-12-20".to_string(),
                designed_mwh: 48001,
                full_mwh: 37300,
                health_pct: 77.7,
                wear_pct: 22.3,
                cycle_count: 12,
            },
            HealthRecord {
                date: "2026-12-22".to_string(),
                designed_mwh: 48001,
                full_mwh: 37233,
                health_pct: 77.6,
                wear_pct: 22.4,
                cycle_count: 13,
            },
        ];
        let csv = format_health_csv(&sample);
        let parsed = parse_health_csv(&csv);
        assert_eq!(parsed, sample);
    }
}
