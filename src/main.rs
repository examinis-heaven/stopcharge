#![windows_subsystem = "windows"]

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};

use stopcharge::{
    enforce_smart_charge_limit, focus_existing_app, get_battery_details, get_battery_status,
    health_history_path, is_asus_optimization_running, is_atkacpi_available, is_autostart_enabled,
    load_calibration_state, load_config, load_health_history, record_health_snapshot,
    save_calibration_state, save_config, set_autostart, set_charge_limit, today_date_string,
    to_wide, BatteryDetails, BatteryStatus, CalibrationState, Config, HealthRecord,
    APP_CLASS_NAME, APP_WINDOW_TITLE, MAX_LIMIT, MIN_LIMIT, MIN_START_LIMIT, WM_APP_QUIT,
    WM_APP_RELOAD, WM_APP_SHOW,
};

const ERROR_ALREADY_EXISTS: u32 = 183;

// Window Messages
const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETCURSOR: u32 = 0x0020;
const WM_COMMAND: u32 = 0x0111;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_POWERBROADCAST: u32 = 0x0218;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_APP_TRAY: u32 = 0x8000 + 10;

// Power events
const PBT_APMRESUMESUSPEND: usize = 0x0007;
const PBT_APMPOWERSTATUSCHANGE: usize = 0x000A;
const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;

// Window styles
const WS_OVERLAPPED: u32 = 0x0000_0000;
const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_MINIMIZEBOX: u32 = 0x0002_0000;
const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;
const HTCLIENT: isize = 1;
const TME_LEAVE: u32 = 0x0000_0002;

// DWM Dark Mode
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;

// GDI constants
const TRANSPARENT: i32 = 1;
const PS_SOLID: i32 = 0;
const PS_NULL: i32 = 5;
const SRCCOPY: u32 = 0x00CC_0020;
const DT_LEFT: u32 = 0x0000_0000;
const DT_CENTER: u32 = 0x0000_0001;
const DT_RIGHT: u32 = 0x0000_0002;
const DT_VCENTER: u32 = 0x0000_0004;
const DT_SINGLELINE: u32 = 0x0000_0020;
const DT_NOPREFIX: u32 = 0x0000_0800;
const DT_END_ELLIPSIS: u32 = 0x0000_8000;
const FW_NORMAL: i32 = 400;
const FW_MEDIUM: i32 = 500;
const FW_SEMIBOLD: i32 = 600;
const FW_BOLD: i32 = 700;
const DEFAULT_CHARSET: u32 = 1;
const OUT_DEFAULT_PRECIS: u32 = 0;
const CLIP_DEFAULT_PRECIS: u32 = 0;
const CLEARTYPE_QUALITY: u32 = 5;
const DEFAULT_PITCH: u32 = 0;
const LOGPIXELSY: i32 = 90;

// Tray / Menu / Icons
const NIM_ADD: u32 = 0x0000_0000;
const NIM_MODIFY: u32 = 0x0000_0001;
const NIM_DELETE: u32 = 0x0000_0002;
const NIF_MESSAGE: u32 = 0x0000_0001;
const NIF_ICON: u32 = 0x0000_0002;
const NIF_TIP: u32 = 0x0000_0004;
const MF_STRING: u32 = 0x0000_0000;
const MF_GRAYED: u32 = 0x0000_0001;
const MF_CHECKED: u32 = 0x0000_0008;
const MF_SEPARATOR: u32 = 0x0000_0800;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_BOTTOMALIGN: u32 = 0x0020;
const IDI_SHIELD: usize = 32518;
const IDI_APPLICATION: usize = 32512;
const IDC_ARROW: usize = 32512;
const IDC_HAND: usize = 32649;

// Timers
const TIMER_BOOT_RETRY_1: usize = 1;
const TIMER_BOOT_RETRY_2: usize = 2;
const TIMER_REFRESH: usize = 3;

// Tray menu IDs
const IDM_TRAY_OPEN: usize = 301;
const IDM_TRAY_60: usize = 302;
const IDM_TRAY_80: usize = 303;
const IDM_TRAY_90: usize = 304;
const IDM_TRAY_100: usize = 305;
const IDM_TRAY_EXIT: usize = 306;

// Modern Dark Palette (Win32 COLORREF = 0x00BBGGRR)
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const COL_BG: u32 = rgb(15, 19, 28); // #0F131C
const COL_CARD: u32 = rgb(24, 30, 44); // #181E2C
const COL_BORDER: u32 = rgb(40, 49, 68); // #283144
const COL_TRACK: u32 = rgb(37, 45, 63); // #252D3F
const COL_BTN_IDLE: u32 = rgb(34, 42, 59); // #222A3B
const COL_BTN_HOVER: u32 = rgb(46, 57, 79); // #2E394F
const COL_ACCENT: u32 = rgb(14, 165, 233); // #0EA5E9
const COL_ACCENT_HOVER: u32 = rgb(56, 189, 248); // #38BDF8
const COL_GREEN: u32 = rgb(34, 197, 94); // #22C55E
const COL_GREEN_BG: u32 = rgb(20, 56, 38); // #143826
const COL_AMBER: u32 = rgb(245, 158, 11); // #F59E0B
const COL_AMBER_BG: u32 = rgb(61, 43, 18); // #3D2B12
const COL_RED: u32 = rgb(239, 68, 68); // #EF4444
const COL_RED_BG: u32 = rgb(64, 24, 29); // #40181D
const COL_BLUE_BG: u32 = rgb(17, 47, 71); // #112F47
const COL_TEXT: u32 = rgb(248, 250, 252); // #F8FAFC
const COL_TEXT_SUB: u32 = rgb(148, 163, 184); // #94A3B8
const COL_TEXT_MUTED: u32 = rgb(100, 116, 139); // #64748B
const COL_WHITE: u32 = rgb(255, 255, 255);

// Logical window size
const WIN_LOGICAL_W: i32 = 480;
const WIN_LOGICAL_H: i32 = 712;
const DI_NORMAL: u32 = 0x0003;
const IMAGE_ICON: u32 = 1;
const LR_DEFAULTCOLOR: u32 = 0x0000_0000;

static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);
static TICK_COUNTER: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Control,
    History,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HitTarget {
    None,
    TabControl,
    TabHistory,
    Preset60,
    Preset80,
    Preset90,
    Preset100,
    Minus,
    Plus,
    Slider,
    StartMinus,
    StartPlus,
    ToggleAutostart,
    BtnFixConflict,
    BtnApply,
    BtnDisable,
    BtnLogNow,
    BtnOpenCsv,
    BtnCalStart,
    BtnCalNext,
    BtnCalCancel,
}

#[derive(Clone, Copy)]
struct RectF {
    l: i32,
    t: i32,
    r: i32,
    b: i32,
}

impl RectF {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.l && x <= self.r && y >= self.t && y <= self.b
    }
    fn to_win(&self) -> Rect {
        Rect {
            left: self.l,
            top: self.t,
            right: self.r,
            bottom: self.b,
        }
    }
}

struct Fonts {
    title: isize,
    big_num: isize,
    h2: isize,
    body: isize,
    body_bold: isize,
    small: isize,
    small_bold: isize,
}

impl Fonts {
    fn new(dpi: i32) -> Self {
        Self {
            title: make_font(15, FW_BOLD, dpi),
            big_num: make_font(26, FW_BOLD, dpi),
            h2: make_font(11, FW_SEMIBOLD, dpi),
            body: make_font(9, FW_NORMAL, dpi),
            body_bold: make_font(9, FW_SEMIBOLD, dpi),
            small: make_font(8, FW_NORMAL, dpi),
            small_bold: make_font(8, FW_MEDIUM, dpi),
        }
    }

    fn destroy(&self) {
        unsafe {
            for f in [
                self.title,
                self.big_num,
                self.h2,
                self.body,
                self.body_bold,
                self.small,
                self.small_bold,
            ] {
                if f != 0 {
                    DeleteObject(f);
                }
            }
        }
    }
}

struct Layout {
    tab_control: RectF,
    tab_history: RectF,
    preset_60: RectF,
    preset_80: RectF,
    preset_90: RectF,
    preset_100: RectF,
    slider_track: RectF,
    slider_hit: RectF,
    btn_minus: RectF,
    btn_plus: RectF,
    btn_start_minus: RectF,
    btn_start_plus: RectF,
    toggle_hit: RectF,
    toggle_pill: RectF,
    conflict_bar: RectF,
    btn_fix_conflict: RectF,
    btn_apply: RectF,
    btn_disable: RectF,
    btn_log_now: RectF,
    btn_open_csv: RectF,
    btn_cal_start: RectF,
    btn_cal_next: RectF,
    btn_cal_cancel: RectF,
}

impl Layout {
    fn compute(dpi: i32) -> Self {
        let s = |v: i32| scale(v, dpi);
        let pad = s(20);
        let card_x = pad;
        let card_w = s(WIN_LOGICAL_W) - pad * 2;
        let inner_x = card_x + s(16);
        let inner_w = card_w - s(32);
        let y_off = s(40); // Space for 2-tab bar

        // Segmented tab bar at y = 64 (height 32)
        let tab_gap = s(6);
        let tab_w = (card_w - s(8) - tab_gap) / 2;
        let tab_control = RectF {
            l: card_x + s(4),
            t: s(68),
            r: card_x + s(4) + tab_w,
            b: s(96),
        };
        let tab_history = RectF {
            l: tab_control.r + tab_gap,
            t: s(68),
            r: card_x + card_w - s(4),
            b: s(96),
        };

        // Card 3 starts at y = 344 + y_off
        let p_y = s(378) + y_off;
        let p_gap = s(10);
        let p_w = (inner_w - p_gap * 3) / 4;
        let p_h = s(32);

        let preset_60 = RectF { l: inner_x, t: p_y, r: inner_x + p_w, b: p_y + p_h };
        let preset_80 = RectF {
            l: preset_60.r + p_gap,
            t: p_y,
            r: preset_60.r + p_gap + p_w,
            b: p_y + p_h,
        };
        let preset_90 = RectF {
            l: preset_80.r + p_gap,
            t: p_y,
            r: preset_80.r + p_gap + p_w,
            b: p_y + p_h,
        };
        let preset_100 = RectF {
            l: preset_90.r + p_gap,
            t: p_y,
            r: inner_x + inner_w,
            b: p_y + p_h,
        };

        // Slider row
        let sl_y = s(434) + y_off;
        let sl_h = s(8);
        let step_w = s(28);
        let step_h = s(28);
        let step_y = s(424) + y_off;
        let btn_minus = RectF { l: inner_x, t: step_y, r: inner_x + step_w, b: step_y + step_h };
        let val_w = s(58);
        let btn_plus = RectF {
            l: inner_x + inner_w - val_w - step_w - s(6),
            t: step_y,
            r: inner_x + inner_w - val_w - s(6),
            b: step_y + step_h,
        };
        let slider_track = RectF {
            l: btn_minus.r + s(14),
            t: sl_y,
            r: btn_plus.l - s(14),
            b: sl_y + sl_h,
        };
        let slider_hit = RectF {
            l: slider_track.l - s(8),
            t: step_y,
            r: slider_track.r + s(8),
            b: step_y + step_h,
        };

        // Start charge (hysteresis) row
        let st_y = s(464) + y_off;
        let st_btn = s(28);
        let st_val_w = s(52);
        let btn_start_plus = RectF {
            l: inner_x + inner_w - st_btn,
            t: st_y,
            r: inner_x + inner_w,
            b: st_y + st_btn,
        };
        let btn_start_minus = RectF {
            l: btn_start_plus.l - st_val_w - st_btn,
            t: st_y,
            r: btn_start_plus.l - st_val_w,
            b: st_y + st_btn,
        };

        // Toggle row
        let tog_y = s(504) + y_off;
        let toggle_pill = RectF {
            l: inner_x,
            t: tog_y,
            r: inner_x + s(40),
            b: tog_y + s(22),
        };
        let toggle_hit = RectF {
            l: inner_x,
            t: tog_y - s(2),
            r: inner_x + inner_w,
            b: tog_y + s(24),
        };

        // Conflict warning bar
        let conflict_bar = RectF {
            l: card_x,
            t: s(542) + y_off,
            r: card_x + card_w,
            b: s(576) + y_off,
        };
        let btn_fix_conflict = RectF {
            l: conflict_bar.r - s(132),
            t: conflict_bar.t + s(5),
            r: conflict_bar.r - s(8),
            b: conflict_bar.b - s(5),
        };

        // Action buttons (Tab 1)
        let act_y = s(586) + y_off;
        let act_h = s(38);
        let act_gap = s(12);
        let apply_w = s(258);
        let btn_apply = RectF {
            l: card_x,
            t: act_y,
            r: card_x + apply_w,
            b: act_y + act_h,
        };
        let btn_disable = RectF {
            l: btn_apply.r + act_gap,
            t: act_y,
            r: card_x + card_w,
            b: act_y + act_h,
        };

        // Tab 2: History card buttons (bottom of card 1, y=350)
        let h_btn_y = s(350);
        let h_btn_h = s(28);
        let btn_log_now = RectF {
            l: inner_x,
            t: h_btn_y,
            r: inner_x + s(132),
            b: h_btn_y + h_btn_h,
        };
        let btn_open_csv = RectF {
            l: btn_log_now.r + s(10),
            t: h_btn_y,
            r: btn_log_now.r + s(122),
            b: h_btn_y + h_btn_h,
        };

        // Tab 2: Calibration card buttons (bottom of card 2, y=600)
        let c_btn_y = s(598);
        let c_btn_h = s(34);
        let btn_cal_start = RectF {
            l: inner_x,
            t: c_btn_y,
            r: inner_x + inner_w,
            b: c_btn_y + c_btn_h,
        };
        let btn_cal_next = RectF {
            l: inner_x,
            t: c_btn_y,
            r: inner_x + s(248),
            b: c_btn_y + c_btn_h,
        };
        let btn_cal_cancel = RectF {
            l: btn_cal_next.r + s(10),
            t: c_btn_y,
            r: inner_x + inner_w,
            b: c_btn_y + c_btn_h,
        };

        Self {
            tab_control,
            tab_history,
            preset_60,
            preset_80,
            preset_90,
            preset_100,
            slider_track,
            slider_hit,
            btn_minus,
            btn_plus,
            btn_start_minus,
            btn_start_plus,
            toggle_hit,
            toggle_pill,
            conflict_bar,
            btn_fix_conflict,
            btn_apply,
            btn_disable,
            btn_log_now,
            btn_open_csv,
            btn_cal_start,
            btn_cal_next,
            btn_cal_cancel,
        }
    }

    fn hit_test(&self, x: i32, y: i32, tab: ActiveTab, conflict_active: bool, cal_active: bool) -> HitTarget {
        if self.tab_control.contains(x, y) {
            return HitTarget::TabControl;
        }
        if self.tab_history.contains(x, y) {
            return HitTarget::TabHistory;
        }

        match tab {
            ActiveTab::Control => {
                if self.preset_60.contains(x, y) {
                    HitTarget::Preset60
                } else if self.preset_80.contains(x, y) {
                    HitTarget::Preset80
                } else if self.preset_90.contains(x, y) {
                    HitTarget::Preset90
                } else if self.preset_100.contains(x, y) {
                    HitTarget::Preset100
                } else if self.btn_minus.contains(x, y) {
                    HitTarget::Minus
                } else if self.btn_plus.contains(x, y) {
                    HitTarget::Plus
                } else if self.slider_hit.contains(x, y) {
                    HitTarget::Slider
                } else if self.btn_start_minus.contains(x, y) {
                    HitTarget::StartMinus
                } else if self.btn_start_plus.contains(x, y) {
                    HitTarget::StartPlus
                } else if self.toggle_hit.contains(x, y) {
                    HitTarget::ToggleAutostart
                } else if conflict_active && self.btn_fix_conflict.contains(x, y) {
                    HitTarget::BtnFixConflict
                } else if self.btn_apply.contains(x, y) {
                    HitTarget::BtnApply
                } else if self.btn_disable.contains(x, y) {
                    HitTarget::BtnDisable
                } else {
                    HitTarget::None
                }
            }
            ActiveTab::History => {
                if self.btn_log_now.contains(x, y) {
                    HitTarget::BtnLogNow
                } else if self.btn_open_csv.contains(x, y) {
                    HitTarget::BtnOpenCsv
                } else if !cal_active && self.btn_cal_start.contains(x, y) {
                    HitTarget::BtnCalStart
                } else if cal_active && self.btn_cal_next.contains(x, y) {
                    HitTarget::BtnCalNext
                } else if cal_active && self.btn_cal_cancel.contains(x, y) {
                    HitTarget::BtnCalCancel
                } else {
                    HitTarget::None
                }
            }
        }
    }
}

struct AppState {
    dpi: i32,
    active_tab: ActiveTab,
    cfg: Config,
    cal: CalibrationState,
    history: Vec<HealthRecord>,
    selected_limit: u8,
    selected_start_limit: u8,
    autostart_checked: bool,
    acpi_ok: bool,
    asus_opt_conflict: bool,
    holding_stop: bool,
    battery: Option<BatteryStatus>,
    details: Option<BatteryDetails>,
    hover: HitTarget,
    dragging_slider: bool,
    tracking_mouse: bool,
    feedback_text: String,
    feedback_color: u32,
    layout: Layout,
    fonts: Option<Fonts>,
}

impl AppState {
    fn new(dpi: i32) -> Self {
        let cfg = load_config();
        let cal = load_calibration_state();
        let details = get_battery_details();
        if let Some(d) = details.as_ref() {
            let _ = record_health_snapshot(d, false);
        }
        let history = load_health_history();

        let selected_limit = if cfg.enabled {
            cfg.limit.clamp(MIN_LIMIT, MAX_LIMIT)
        } else {
            90
        };
        let max_start = selected_limit.saturating_sub(5).max(MIN_START_LIMIT);
        let selected_start_limit = cfg.start_limit.clamp(MIN_START_LIMIT, max_start);
        let autostart_checked = if cfg.enabled {
            is_autostart_enabled()
        } else {
            true
        };
        let asus_opt_conflict = is_asus_optimization_running();
        let feedback_text = if cal.active {
            format!("Mode Kalibrasi aktif — Langkah {}/4 sedang berjalan.", cal.step)
        } else if cfg.enabled {
            if cfg.limit < 100 {
                format!(
                    "Aktif: stop {}%, cas lagi < {}%. Tutup [X] agar tetap di tray.",
                    cfg.limit, cfg.start_limit
                )
            } else {
                "Batas cas 100% (Full Charge).".to_string()
            }
        } else {
            "Atur Stop & Mulai Cas (misal 90% & 50%) lalu klik Terapkan.".to_string()
        };
        let feedback_color = if cal.active {
            COL_AMBER
        } else if cfg.enabled {
            COL_GREEN
        } else {
            COL_TEXT_SUB
        };

        Self {
            dpi,
            active_tab: ActiveTab::Control,
            cfg,
            cal,
            history,
            selected_limit,
            selected_start_limit,
            autostart_checked,
            acpi_ok: is_atkacpi_available(),
            asus_opt_conflict,
            holding_stop: cfg.holding_stop,
            battery: get_battery_status().ok(),
            details,
            hover: HitTarget::None,
            dragging_slider: false,
            tracking_mouse: false,
            feedback_text,
            feedback_color,
            layout: Layout::compute(dpi),
            fonts: None,
        }
    }

    fn clamp_start_limit(&mut self) {
        let max_start = self.selected_limit.saturating_sub(5).max(MIN_START_LIMIT);
        self.selected_start_limit = self.selected_start_limit.clamp(MIN_START_LIMIT, max_start);
    }

    fn refresh_telemetry(&mut self) {
        self.cfg = load_config();
        self.cal = load_calibration_state();
        self.acpi_ok = is_atkacpi_available();
        self.asus_opt_conflict = is_asus_optimization_running();
        self.battery = get_battery_status().ok();
        self.details = get_battery_details();
        if let Some(d) = self.details.as_ref() {
            if let Ok(true) = record_health_snapshot(d, false) {
                self.history = load_health_history();
            }
        }
    }

    fn limit_from_x(&self, x: i32) -> u8 {
        let tr = self.layout.slider_track;
        let width = (tr.r - tr.l).max(1) as f32;
        let ratio = ((x - tr.l) as f32 / width).clamp(0.0, 1.0);
        let val = MIN_LIMIT as f32 + ratio * (MAX_LIMIT - MIN_LIMIT) as f32;
        (val.round() as u8).clamp(MIN_LIMIT, MAX_LIMIT)
    }
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct PaintStruct {
    hdc: isize,
    f_erase: i32,
    rc_paint: Rect,
    f_restore: i32,
    f_inc_update: i32,
    rgb_reserved: [u8; 32],
}

#[repr(C)]
struct TrackMouseEventStruct {
    cb_size: u32,
    dw_flags: u32,
    hwnd_track: isize,
    dw_hover_time: u32,
}

#[repr(C)]
struct Msg {
    hwnd: isize,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: Point,
    l_private: u32,
}

type WndProc = unsafe extern "system" fn(isize, u32, usize, isize) -> isize;

#[repr(C)]
struct WndClassW {
    style: u32,
    lpfn_wnd_proc: WndProc,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: isize,
    h_icon: isize,
    h_cursor: isize,
    hbr_background: isize,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
}

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    h_wnd: isize,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: isize,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
    guid_item: Guid,
    h_balloon_icon: isize,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(
        lpMutexAttributes: *const c_void,
        bInitialOwner: i32,
        lpName: *const u16,
    ) -> isize;
    fn GetLastError() -> u32;
    fn GetModuleHandleW(lpModuleName: *const u16) -> isize;
    fn LoadLibraryW(lpLibFileName: *const u16) -> isize;
    fn GetProcAddress(hModule: isize, lpProcName: *const u8) -> *const c_void;
    fn FreeLibrary(hLibModule: isize) -> i32;
    fn CloseHandle(hObject: isize) -> i32;
}

unsafe fn enable_dark_title_bar(hwnd: isize) {
    let dll = to_wide("dwmapi.dll");
    let hmod = LoadLibraryW(dll.as_ptr());
    if hmod == 0 {
        return;
    }
    let sym = b"DwmSetWindowAttribute\0";
    let proc_ptr = GetProcAddress(hmod, sym.as_ptr());
    if !proc_ptr.is_null() {
        type DwmSetAttrFn = unsafe extern "system" fn(isize, u32, *const c_void, u32) -> i32;
        let func: DwmSetAttrFn = std::mem::transmute(proc_ptr);
        let dark: i32 = 1;
        let _ = func(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const c_void,
            4,
        );
    }
    FreeLibrary(hmod);
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateFontW(
        cHeight: i32,
        cWidth: i32,
        cEscapement: i32,
        cOrientation: i32,
        cWeight: i32,
        bItalic: u32,
        bUnderline: u32,
        bStrikeOut: u32,
        iCharSet: u32,
        iOutPrecision: u32,
        iClipPrecision: u32,
        iQuality: u32,
        iPitchAndFamily: u32,
        pszFaceName: *const u16,
    ) -> isize;
    fn CreateSolidBrush(color: u32) -> isize;
    fn CreatePen(iStyle: i32, cWidth: i32, color: u32) -> isize;
    fn SelectObject(hdc: isize, h: isize) -> isize;
    fn DeleteObject(ho: isize) -> i32;
    fn CreateCompatibleDC(hdc: isize) -> isize;
    fn CreateCompatibleBitmap(hdc: isize, cx: i32, cy: i32) -> isize;
    fn DeleteDC(hdc: isize) -> i32;
    fn BitBlt(
        hdc: isize,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdcSrc: isize,
        x1: i32,
        y1: i32,
        rop: u32,
    ) -> i32;
    fn RoundRect(
        hdc: isize,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> i32;
    fn Ellipse(hdc: isize, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn SetBkMode(hdc: isize, mode: i32) -> i32;
    fn SetTextColor(hdc: isize, color: u32) -> u32;
    fn GetDeviceCaps(hdc: isize, index: i32) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn SetProcessDPIAware() -> i32;
    fn GetDC(hWnd: isize) -> isize;
    fn ReleaseDC(hWnd: isize, hDC: isize) -> i32;
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn GetClientRect(hWnd: isize, lpRect: *mut Rect) -> i32;
    fn AdjustWindowRectEx(lpRect: *mut Rect, dwStyle: u32, bMenu: i32, dwExStyle: u32) -> i32;
    fn RegisterClassW(lpWndClass: *const WndClassW) -> u16;
    fn RegisterWindowMessageW(lpString: *const u16) -> u32;
    fn CreateWindowExW(
        dwExStyle: u32,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: u32,
        X: i32,
        Y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: isize,
        hMenu: isize,
        hInstance: isize,
        lpParam: *const c_void,
    ) -> isize;
    fn ShowWindow(hWnd: isize, nCmdShow: i32) -> i32;
    fn UpdateWindow(hWnd: isize) -> i32;
    fn InvalidateRect(hWnd: isize, lpRect: *const Rect, bErase: i32) -> i32;
    fn BeginPaint(hWnd: isize, lpPaint: *mut PaintStruct) -> isize;
    fn EndPaint(hWnd: isize, lpPaint: *const PaintStruct) -> i32;
    fn FillRect(hDC: isize, lprc: *const Rect, hbr: isize) -> i32;
    fn DrawTextW(
        hdc: isize,
        lpchText: *const u16,
        cchText: i32,
        lprc: *mut Rect,
        format: u32,
    ) -> i32;
    fn DestroyWindow(hWnd: isize) -> i32;
    fn DefWindowProcW(hWnd: isize, Msg: u32, wParam: usize, lParam: isize) -> isize;
    fn GetMessageW(lpMsg: *mut Msg, hWnd: isize, wMsgFilterMin: u32, wMsgFilterMax: u32) -> i32;
    fn TranslateMessage(lpMsg: *const Msg) -> i32;
    fn DispatchMessageW(lpMsg: *const Msg) -> isize;
    fn PostQuitMessage(nExitCode: i32);
    fn PostMessageW(hWnd: isize, Msg: u32, wParam: usize, lParam: isize) -> i32;
    fn SetTimer(hWnd: isize, nIDEvent: usize, uElapse: u32, lpTimerFunc: *const c_void) -> usize;
    fn KillTimer(hWnd: isize, uIDEvent: usize) -> i32;
    fn LoadIconW(hInstance: isize, lpIconName: *const u16) -> isize;
    fn LoadImageW(
        hInst: isize,
        name: *const u16,
        img_type: u32,
        cx: i32,
        cy: i32,
        fuLoad: u32,
    ) -> isize;
    fn DrawIconEx(
        hdc: isize,
        xLeft: i32,
        yTop: i32,
        hIcon: isize,
        cxWidth: i32,
        cyWidth: i32,
        istepIfAniCur: u32,
        hbrFlickerFreeDraw: isize,
        diFlags: u32,
    ) -> i32;
    fn DestroyIcon(hIcon: isize) -> i32;
    fn LoadCursorW(hInstance: isize, lpCursorName: *const u16) -> isize;
    fn SetCursor(hCursor: isize) -> isize;
    fn SetCapture(hWnd: isize) -> isize;
    fn ReleaseCapture() -> i32;
    fn TrackMouseEvent(lpEventTrack: *mut TrackMouseEventStruct) -> i32;
    fn CreatePopupMenu() -> isize;
    fn AppendMenuW(hMenu: isize, uFlags: u32, uIDNewItem: usize, lpNewItem: *const u16) -> i32;
    fn TrackPopupMenu(
        hMenu: isize,
        uFlags: u32,
        x: i32,
        y: i32,
        nReserved: i32,
        hWnd: isize,
        prcRect: *const c_void,
    ) -> i32;
    fn DestroyMenu(hMenu: isize) -> i32;
    fn GetCursorPos(lpPoint: *mut Point) -> i32;
    fn SetForegroundWindow(hWnd: isize) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(dwMessage: u32, lpData: *const NotifyIconDataW) -> i32;
    fn ShellExecuteW(
        hwnd: isize,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> isize;
}

fn get_system_dpi() -> i32 {
    unsafe {
        let hdc = GetDC(0);
        if hdc == 0 {
            return 96;
        }
        let dpi = GetDeviceCaps(hdc, LOGPIXELSY);
        ReleaseDC(0, hdc);
        if dpi > 0 { dpi } else { 96 }
    }
}

fn scale(px: i32, dpi: i32) -> i32 {
    (px * dpi + 48) / 96
}

fn make_font(pt: i32, weight: i32, dpi: i32) -> isize {
    let height = -(pt * dpi + 36) / 72;
    let face = to_wide("Segoe UI");
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            DEFAULT_PITCH,
            face.as_ptr(),
        )
    }
}

fn load_app_icon() -> isize {
    unsafe {
        let h_inst = GetModuleHandleW(std::ptr::null());
        let custom = LoadIconW(h_inst, 1 as *const u16);
        if custom != 0 {
            return custom;
        }
        let icon = LoadIconW(0, IDI_SHIELD as *const u16);
        if icon != 0 {
            icon
        } else {
            LoadIconW(0, IDI_APPLICATION as *const u16)
        }
    }
}

fn load_header_icon(size: i32) -> isize {
    unsafe {
        let h_inst = GetModuleHandleW(std::ptr::null());
        LoadImageW(h_inst, 1 as *const u16, IMAGE_ICON, size, size, LR_DEFAULTCOLOR)
    }
}

// Drawing helpers
unsafe fn draw_round_box(hdc: isize, r: RectF, radius: i32, fill: u32, border: Option<u32>) {
    let brush = CreateSolidBrush(fill);
    let pen = match border {
        Some(c) => CreatePen(PS_SOLID, 1, c),
        None => CreatePen(PS_NULL, 0, 0),
    };
    let old_b = SelectObject(hdc, brush);
    let old_p = SelectObject(hdc, pen);
    RoundRect(hdc, r.l, r.t, r.r, r.b, radius, radius);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush);
    DeleteObject(pen);
}

unsafe fn draw_circle(hdc: isize, cx: i32, cy: i32, rad: i32, fill: u32, border: Option<u32>) {
    let brush = CreateSolidBrush(fill);
    let pen = match border {
        Some(c) => CreatePen(PS_SOLID, 2, c),
        None => CreatePen(PS_NULL, 0, 0),
    };
    let old_b = SelectObject(hdc, brush);
    let old_p = SelectObject(hdc, pen);
    Ellipse(hdc, cx - rad, cy - rad, cx + rad, cy + rad);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush);
    DeleteObject(pen);
}

unsafe fn draw_text(hdc: isize, text: &str, r: RectF, font: isize, color: u32, flags: u32) {
    let old_f = SelectObject(hdc, font);
    SetTextColor(hdc, color);
    let wide = to_wide(text);
    let mut wr = r.to_win();
    DrawTextW(hdc, wide.as_ptr(), -1, &mut wr, flags | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
    SelectObject(hdc, old_f);
}

fn paint_ui(hwnd: isize) {
    let mut ps = PaintStruct {
        hdc: 0,
        f_erase: 0,
        rc_paint: Rect { left: 0, top: 0, right: 0, bottom: 0 },
        f_restore: 0,
        f_inc_update: 0,
        rgb_reserved: [0; 32],
    };

    unsafe {
        let hdc_screen = BeginPaint(hwnd, &mut ps);
        if hdc_screen == 0 {
            return;
        }

        let mut rc = Rect { left: 0, top: 0, right: 0, bottom: 0 };
        GetClientRect(hwnd, &mut rc);
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);

        let hdc = CreateCompatibleDC(hdc_screen);
        let bmp = CreateCompatibleBitmap(hdc_screen, w, h);
        let old_bmp = SelectObject(hdc, bmp);

        // Background
        let bg_brush = CreateSolidBrush(COL_BG);
        FillRect(hdc, &rc, bg_brush);
        DeleteObject(bg_brush);
        SetBkMode(hdc, TRANSPARENT);

        STATE.with(|st| {
            let borrow = st.borrow();
            let Some(app) = borrow.as_ref() else { return; };
            let Some(fonts) = app.fonts.as_ref() else { return; };

            let dpi = app.dpi;
            let s = |v: i32| scale(v, dpi);
            let pad = s(20);
            let card_w = w - pad * 2;
            let inner_x = pad + s(16);
            let inner_w = card_w - s(32);

            // --- HEADER (Logo + Title + Status Pill) ---
            let logo_sz = s(38);
            let h_logo = load_header_icon(logo_sz);
            if h_logo != 0 {
                DrawIconEx(hdc, pad, s(16), h_logo, logo_sz, logo_sz, 0, 0, DI_NORMAL);
                DestroyIcon(h_logo);
            }
            let title_x = pad + logo_sz + s(12);
            draw_text(
                hdc,
                "StopCharge ASUS",
                RectF { l: title_x, t: s(14), r: w - pad - s(124), b: s(38) },
                fonts.title,
                COL_TEXT,
                DT_LEFT | DT_VCENTER,
            );
            draw_text(
                hdc,
                "Batas Cas Otomatis & Kesehatan Baterai",
                RectF { l: title_x, t: s(38), r: w - pad - s(124), b: s(56) },
                fonts.small,
                COL_TEXT_SUB,
                DT_LEFT | DT_VCENTER,
            );

            // Top-right status pill
            let (pill_txt, pill_bg, pill_fg) = if app.cfg.enabled && app.cfg.limit < 100 {
                if app.holding_stop {
                    (
                        format!("HOLD  •  {}-{}%", app.cfg.start_limit, app.cfg.limit),
                        COL_GREEN_BG,
                        COL_GREEN,
                    )
                } else {
                    (
                        format!("AKTIF  •  {}-{}%", app.cfg.start_limit, app.cfg.limit),
                        COL_BLUE_BG,
                        COL_ACCENT_HOVER,
                    )
                }
            } else {
                ("NONAKTIF".to_string(), COL_BTN_IDLE, COL_TEXT_SUB)
            };
            let pill_r = RectF {
                l: w - pad - s(116),
                t: s(16),
                r: w - pad,
                b: s(40),
            };
            draw_round_box(hdc, pill_r, s(12), pill_bg, Some(pill_fg));
            draw_text(
                hdc,
                &pill_txt,
                pill_r,
                fonts.small_bold,
                pill_fg,
                DT_CENTER | DT_VCENTER,
            );

            // --- SEGMENTED TAB BAR ---
            let tab_bg = RectF { l: pad, t: s(64), r: w - pad, b: s(100) };
            draw_round_box(hdc, tab_bg, s(10), COL_CARD, Some(COL_BORDER));
            for (tab, rect, label) in [
                (ActiveTab::Control, app.layout.tab_control, "Kontrol Baterai"),
                (ActiveTab::History, app.layout.tab_history, "Riwayat & Kalibrasi"),
            ] {
                let active = app.active_tab == tab;
                let hovered = (tab == ActiveTab::Control && app.hover == HitTarget::TabControl)
                    || (tab == ActiveTab::History && app.hover == HitTarget::TabHistory);
                let (bg, fg) = if active {
                    (COL_ACCENT, COL_WHITE)
                } else if hovered {
                    (COL_BTN_HOVER, COL_TEXT)
                } else {
                    (COL_CARD, COL_TEXT_SUB)
                };
                if active || hovered {
                    draw_round_box(hdc, rect, s(8), bg, None);
                }
                draw_text(hdc, label, rect, fonts.body_bold, fg, DT_CENTER | DT_VCENTER);
            }

            let y_off = s(40);
            if app.active_tab == ActiveTab::Control {
            // --- CARD 1: STATUS BATERAI ---
            let c1 = RectF { l: pad, t: s(68) + y_off, r: w - pad, b: s(194) + y_off };
            draw_round_box(hdc, c1, s(14), COL_CARD, Some(COL_BORDER));

            let (pct, state_str, state_col) = match app.battery {
                Some(b) => {
                    let col = if b.is_charging {
                        COL_ACCENT_HOVER
                    } else if b.ac_connected {
                        COL_GREEN
                    } else if b.percent <= 20 {
                        COL_RED
                    } else {
                        COL_TEXT
                    };
                    (b.percent, b.state_text(), col)
                }
                None => (0, "Tidak terbaca", COL_TEXT_SUB),
            };

            draw_text(
                hdc,
                &format!("{pct}%"),
                RectF { l: inner_x, t: s(78) + y_off, r: inner_x + s(108), b: s(122) + y_off },
                fonts.big_num,
                COL_TEXT,
                DT_LEFT | DT_VCENTER,
            );
            draw_text(
                hdc,
                state_str,
                RectF { l: inner_x + s(108), t: s(82) + y_off, r: inner_x + inner_w, b: s(102) + y_off },
                fonts.body_bold,
                state_col,
                DT_RIGHT | DT_VCENTER,
            );

            let watt_str = match app.details.as_ref().and_then(|d| d.rate_mw) {
                Some(mw) if mw > 0 => format!("+{:.1} W (Mengisi)", mw as f32 / 1000.0),
                Some(mw) if mw < 0 => format!("{:.1} W (Terpakai)", mw as f32 / 1000.0),
                Some(_) => "0.0 W (Standby / Berhenti Cas)".to_string(),
                None => "Daya: -".to_string(),
            };
            draw_text(
                hdc,
                &watt_str,
                RectF { l: inner_x + s(108), t: s(102) + y_off, r: inner_x + inner_w, b: s(120) + y_off },
                fonts.small,
                COL_TEXT_SUB,
                DT_RIGHT | DT_VCENTER,
            );

            // Progress bar + charge limit marker
            let bar = RectF { l: inner_x, t: s(130) + y_off, r: inner_x + inner_w, b: s(142) + y_off };
            draw_round_box(hdc, bar, s(6), COL_TRACK, None);
            let fill_w = ((inner_w as f32) * (pct.min(100) as f32 / 100.0)).round() as i32;
            if fill_w > s(4) {
                let fill_col = if pct <= 20 {
                    COL_RED
                } else if app.cfg.enabled && pct >= app.cfg.limit {
                    COL_GREEN
                } else {
                    COL_ACCENT
                };
                draw_round_box(
                    hdc,
                    RectF { l: bar.l, t: bar.t, r: bar.l + fill_w, b: bar.b },
                    s(6),
                    fill_col,
                    None,
                );
            }
            if app.cfg.enabled && app.cfg.limit < 100 {
                // Start-charge marker (amber)
                let sx = bar.l + ((inner_w as f32) * (app.cfg.start_limit as f32 / 100.0)).round() as i32;
                let s_marker = RectF {
                    l: sx - s(1),
                    t: bar.t - s(2),
                    r: sx + s(2),
                    b: bar.b + s(2),
                };
                draw_round_box(hdc, s_marker, s(2), COL_AMBER, None);

                // Stop-charge marker (white)
                let mx = bar.l + ((inner_w as f32) * (app.cfg.limit as f32 / 100.0)).round() as i32;
                let marker = RectF {
                    l: mx - s(2),
                    t: bar.t - s(3),
                    r: mx + s(2),
                    b: bar.b + s(3),
                };
                draw_round_box(hdc, marker, s(2), COL_WHITE, None);
            }

            // 3 Mini metrics row
            let col_w = inner_w / 3;
            let (cap_val, volt_val, mode_val) = match app.details.as_ref() {
                Some(d) => {
                    let cap = if d.full_charged_mwh > 0 {
                        format!(
                            "{:.1} / {:.1} Wh",
                            d.current_mwh as f32 / 1000.0,
                            d.full_charged_mwh as f32 / 1000.0
                        )
                    } else {
                        "-".to_string()
                    };
                    let volt = match d.voltage_mv {
                        Some(mv) => format!("{:.2} V", mv as f32 / 1000.0),
                        None => "-".to_string(),
                    };
                    let drv = if app.acpi_ok {
                        "ASUS EC OK".to_string()
                    } else {
                        "Driver Off".to_string()
                    };
                    (cap, volt, drv)
                }
                None => (
                    "-".to_string(),
                    "-".to_string(),
                    if app.acpi_ok { "ASUS EC OK".to_string() } else { "Driver Off".to_string() },
                ),
            };

            for (idx, (lbl, val)) in [
                ("Kapasitas Saat Ini", cap_val.as_str()),
                ("Tegangan", volt_val.as_str()),
                ("Kontrol Hardware", mode_val.as_str()),
            ]
            .iter()
            .enumerate()
            {
                let x0 = inner_x + (idx as i32) * col_w;
                let align = if idx == 0 {
                    DT_LEFT
                } else if idx == 1 {
                    DT_CENTER
                } else {
                    DT_RIGHT
                };
                draw_text(
                    hdc,
                    lbl,
                    RectF { l: x0, t: s(151) + y_off, r: x0 + col_w, b: s(166) + y_off },
                    fonts.small,
                    COL_TEXT_MUTED,
                    align | DT_VCENTER,
                );
                draw_text(
                    hdc,
                    val,
                    RectF { l: x0, t: s(167) + y_off, r: x0 + col_w, b: s(185) + y_off },
                    fonts.body_bold,
                    COL_TEXT,
                    align | DT_VCENTER,
                );
            }

            // --- CARD 2: KESEHATAN BATERAI ---
            let c2 = RectF { l: pad, t: s(206) + y_off, r: w - pad, b: s(332) + y_off };
            draw_round_box(hdc, c2, s(14), COL_CARD, Some(COL_BORDER));

            draw_text(
                hdc,
                "Kesehatan Baterai (Battery Health)",
                RectF { l: inner_x, t: s(216) + y_off, r: inner_x + s(240), b: s(236) + y_off },
                fonts.h2,
                COL_TEXT,
                DT_LEFT | DT_VCENTER,
            );

            let (health_pct, health_lbl, h_col, h_bg, design_s, full_s, wear_s, chem_s) =
                match app.details.as_ref() {
                    Some(d) if d.designed_mwh > 0 => {
                        let hp = d.health_percent();
                        let (hc, hbg) = if hp >= 85.0 {
                            (COL_GREEN, COL_GREEN_BG)
                        } else if hp >= 70.0 {
                            (COL_ACCENT_HOVER, COL_BLUE_BG)
                        } else if hp >= 50.0 {
                            (COL_AMBER, COL_AMBER_BG)
                        } else {
                            (COL_RED, COL_RED_BG)
                        };
                        let cyc = if d.cycle_count > 0 {
                            format!("{}  •  {} siklus", d.chemistry, d.cycle_count)
                        } else {
                            format!("{} (Lithium-Ion)", d.chemistry)
                        };
                        (
                            hp,
                            format!("{:.1}%  •  {}", hp, d.health_label()),
                            hc,
                            hbg,
                            format!("{:.1} Wh ({} mWh)", d.designed_mwh as f32 / 1000.0, d.designed_mwh),
                            format!(
                                "{:.1} Wh ({} mWh)",
                                d.full_charged_mwh as f32 / 1000.0,
                                d.full_charged_mwh
                            ),
                            format!("{:.1}% berkurang", d.wear_percent()),
                            cyc,
                        )
                    }
                    _ => (
                        0.0,
                        "Tidak tersedia".to_string(),
                        COL_TEXT_SUB,
                        COL_BTN_IDLE,
                        "-".to_string(),
                        "-".to_string(),
                        "-".to_string(),
                        "-".to_string(),
                    ),
                };

            let h_pill = RectF {
                l: inner_x + inner_w - s(148),
                t: s(215) + y_off,
                r: inner_x + inner_w,
                b: s(237) + y_off,
            };
            draw_round_box(hdc, h_pill, s(10), h_bg, None);
            draw_text(
                hdc,
                &health_lbl,
                h_pill,
                fonts.small_bold,
                h_col,
                DT_CENTER | DT_VCENTER,
            );

            // Health bar
            let hbar = RectF { l: inner_x, t: s(246) + y_off, r: inner_x + inner_w, b: s(255) + y_off };
            draw_round_box(hdc, hbar, s(4), COL_TRACK, None);
            let hfill = ((inner_w as f32) * (health_pct / 100.0)).round() as i32;
            if hfill > s(4) {
                draw_round_box(
                    hdc,
                    RectF { l: hbar.l, t: hbar.t, r: hbar.l + hfill, b: hbar.b },
                    s(4),
                    h_col,
                    None,
                );
            }

            // 2x2 spec grid
            let half = inner_w / 2;
            let specs = [
                (0, 0, "Kapasitas Desain (Baru)", design_s.as_str()),
                (1, 0, "Kapasitas Penuh Saat Ini", full_s.as_str()),
                (0, 1, "Tingkat Aus (Wear Level)", wear_s.as_str()),
                (1, 1, "Tipe Baterai", chem_s.as_str()),
            ];
            for (cx, cy, lbl, val) in specs {
                let x0 = inner_x + cx * half;
                let y0 = s(263) + y_off + cy * s(32);
                draw_text(
                    hdc,
                    lbl,
                    RectF { l: x0, t: y0, r: x0 + half - s(6), b: y0 + s(14) },
                    fonts.small,
                    COL_TEXT_MUTED,
                    DT_LEFT | DT_VCENTER,
                );
                draw_text(
                    hdc,
                    val,
                    RectF { l: x0, t: y0 + s(14), r: x0 + half - s(6), b: y0 + s(30) },
                    fonts.body_bold,
                    COL_TEXT,
                    DT_LEFT | DT_VCENTER,
                );
            }

            // --- CARD 3: PENGATURAN BATAS CAS ---
            let c3 = RectF { l: pad, t: s(344) + y_off, r: w - pad, b: s(534) + y_off };
            draw_round_box(hdc, c3, s(14), COL_CARD, Some(COL_BORDER));

            draw_text(
                hdc,
                "Atur Batas Berhenti Cas (60% - 100%)",
                RectF { l: inner_x, t: s(352) + y_off, r: inner_x + inner_w, b: s(372) + y_off },
                fonts.h2,
                COL_TEXT,
                DT_LEFT | DT_VCENTER,
            );

            // Preset pills
            for (target, val, rect, label) in [
                (HitTarget::Preset60, 60u8, app.layout.preset_60, "60%"),
                (HitTarget::Preset80, 80u8, app.layout.preset_80, "80%"),
                (HitTarget::Preset90, 90u8, app.layout.preset_90, "90%"),
                (HitTarget::Preset100, 100u8, app.layout.preset_100, "100%"),
            ] {
                let selected = app.selected_limit == val;
                let hovered = app.hover == target;
                let (bg, fg, border) = if selected {
                    (COL_ACCENT, COL_WHITE, Some(COL_ACCENT_HOVER))
                } else if hovered {
                    (COL_BTN_HOVER, COL_TEXT, Some(COL_BORDER))
                } else {
                    (COL_BTN_IDLE, COL_TEXT_SUB, Some(COL_BORDER))
                };
                draw_round_box(hdc, rect, s(8), bg, border);
                draw_text(hdc, label, rect, fonts.body_bold, fg, DT_CENTER | DT_VCENTER);
            }

            // Stepper [-]
            let m_bg = if app.hover == HitTarget::Minus { COL_BTN_HOVER } else { COL_BTN_IDLE };
            draw_round_box(hdc, app.layout.btn_minus, s(8), m_bg, Some(COL_BORDER));
            draw_text(hdc, "-", app.layout.btn_minus, fonts.h2, COL_TEXT, DT_CENTER | DT_VCENTER);

            // Stepper [+]
            let p_bg = if app.hover == HitTarget::Plus { COL_BTN_HOVER } else { COL_BTN_IDLE };
            draw_round_box(hdc, app.layout.btn_plus, s(8), p_bg, Some(COL_BORDER));
            draw_text(hdc, "+", app.layout.btn_plus, fonts.h2, COL_TEXT, DT_CENTER | DT_VCENTER);

            // Custom Slider
            let tr = app.layout.slider_track;
            draw_round_box(hdc, tr, s(4), COL_TRACK, None);
            let ratio = (app.selected_limit - MIN_LIMIT) as f32 / (MAX_LIMIT - MIN_LIMIT) as f32;
            let thumb_x = tr.l + ((tr.r - tr.l) as f32 * ratio).round() as i32;
            let thumb_y = (tr.t + tr.b) / 2;
            if thumb_x > tr.l + s(2) {
                draw_round_box(
                    hdc,
                    RectF { l: tr.l, t: tr.t, r: thumb_x, b: tr.b },
                    s(4),
                    COL_ACCENT,
                    None,
                );
            }
            let thumb_rad = if app.dragging_slider || app.hover == HitTarget::Slider {
                s(10)
            } else {
                s(8)
            };
            draw_circle(hdc, thumb_x, thumb_y, thumb_rad, COL_WHITE, Some(COL_ACCENT));

            // Selected limit readout
            draw_text(
                hdc,
                &format!("{}%", app.selected_limit),
                RectF {
                    l: app.layout.btn_plus.r + s(6),
                    t: app.layout.btn_plus.t,
                    r: inner_x + inner_w,
                    b: app.layout.btn_plus.b,
                },
                fonts.title,
                COL_ACCENT_HOVER,
                DT_RIGHT | DT_VCENTER,
            );

            // Start-charge (hysteresis) row
            let sm = app.layout.btn_start_minus;
            let sp = app.layout.btn_start_plus;
            draw_text(
                hdc,
                "Mulai cas lagi jika di bawah:",
                RectF {
                    l: inner_x,
                    t: sm.t,
                    r: sm.l - s(8),
                    b: sm.b,
                },
                fonts.body,
                COL_TEXT_SUB,
                DT_LEFT | DT_VCENTER,
            );
            let sm_bg = if app.hover == HitTarget::StartMinus { COL_BTN_HOVER } else { COL_BTN_IDLE };
            draw_round_box(hdc, sm, s(8), sm_bg, Some(COL_BORDER));
            draw_text(hdc, "-", sm, fonts.h2, COL_TEXT, DT_CENTER | DT_VCENTER);

            draw_text(
                hdc,
                &format!("{}%", app.selected_start_limit),
                RectF { l: sm.r, t: sm.t, r: sp.l, b: sp.b },
                fonts.body_bold,
                COL_AMBER,
                DT_CENTER | DT_VCENTER,
            );

            let sp_bg = if app.hover == HitTarget::StartPlus { COL_BTN_HOVER } else { COL_BTN_IDLE };
            draw_round_box(hdc, sp, s(8), sp_bg, Some(COL_BORDER));
            draw_text(hdc, "+", sp, fonts.h2, COL_TEXT, DT_CENTER | DT_VCENTER);

            // Modern Toggle Switch for Auto-Start
            let tp = app.layout.toggle_pill;
            let tog_bg = if app.autostart_checked { COL_ACCENT } else { COL_TRACK };
            draw_round_box(hdc, tp, s(11), tog_bg, Some(COL_BORDER));
            let knob_r = s(8);
            let knob_x = if app.autostart_checked {
                tp.r - s(11)
            } else {
                tp.l + s(11)
            };
            let knob_y = (tp.t + tp.b) / 2;
            draw_circle(hdc, knob_x, knob_y, knob_r, COL_WHITE, None);

            draw_text(
                hdc,
                "Nyala otomatis saat laptop hidup / setelah restart",
                RectF {
                    l: tp.r + s(10),
                    t: tp.t - s(1),
                    r: inner_x + inner_w,
                    b: tp.b + s(1),
                },
                fonts.body,
                if app.hover == HitTarget::ToggleAutostart {
                    COL_TEXT
                } else {
                    COL_TEXT_SUB
                },
                DT_LEFT | DT_VCENTER,
            );

            // --- CONFLICT WARNING / READY BANNER ---
            let cb = app.layout.conflict_bar;
            if app.asus_opt_conflict {
                draw_round_box(hdc, cb, s(10), COL_AMBER_BG, Some(COL_AMBER));
                draw_text(
                    hdc,
                    "Layanan MyASUS aktif (bisa reset cas ke 100%)",
                    RectF {
                        l: cb.l + s(12),
                        t: cb.t,
                        r: app.layout.btn_fix_conflict.l - s(8),
                        b: cb.b,
                    },
                    fonts.small_bold,
                    COL_AMBER,
                    DT_LEFT | DT_VCENTER,
                );
                let fix_bg = if app.hover == HitTarget::BtnFixConflict {
                    COL_AMBER
                } else {
                    rgb(180, 110, 8)
                };
                draw_round_box(hdc, app.layout.btn_fix_conflict, s(7), fix_bg, None);
                draw_text(
                    hdc,
                    "Matikan Konflik",
                    app.layout.btn_fix_conflict,
                    fonts.small_bold,
                    COL_WHITE,
                    DT_CENTER | DT_VCENTER,
                );
            } else {
                draw_round_box(hdc, cb, s(10), COL_GREEN_BG, Some(COL_GREEN));
                draw_text(
                    hdc,
                    "Siap! Tidak ada konflik layanan MyASUS — batas cas dikunci penuh.",
                    RectF { l: cb.l + s(12), t: cb.t, r: cb.r - s(12), b: cb.b },
                    fonts.small_bold,
                    COL_GREEN,
                    DT_CENTER | DT_VCENTER,
                );
            }

            // --- ACTION BUTTONS ---
            let apply_bg = if app.hover == HitTarget::BtnApply {
                COL_ACCENT_HOVER
            } else {
                COL_ACCENT
            };
            draw_round_box(hdc, app.layout.btn_apply, s(10), apply_bg, None);
            draw_text(
                hdc,
                "Terapkan & Nyalakan",
                app.layout.btn_apply,
                fonts.h2,
                COL_WHITE,
                DT_CENTER | DT_VCENTER,
            );

            let dis_bg = if app.hover == HitTarget::BtnDisable {
                COL_RED_BG
            } else {
                COL_BTN_IDLE
            };
            let dis_border = if app.hover == HitTarget::BtnDisable {
                COL_RED
            } else {
                COL_BORDER
            };
            let dis_fg = if app.hover == HitTarget::BtnDisable {
                COL_RED
            } else {
                COL_TEXT_SUB
            };
            draw_round_box(hdc, app.layout.btn_disable, s(10), dis_bg, Some(dis_border));
            draw_text(
                hdc,
                "Matikan (100%)",
                app.layout.btn_disable,
                fonts.body_bold,
                dis_fg,
                DT_CENTER | DT_VCENTER,
            );

            // --- FOOTER FEEDBACK & BRANDING ---
            } else {
                // ==========================================================
                // TAB 2: RIWAYAT KESEHATAN BATERAI & TABEL KALIBRASI
                // ==========================================================

                // CARD A: RIWAYAT KESEHATAN BATERAI
                let ch = RectF { l: pad, t: s(112), r: w - pad, b: s(390) };
                draw_round_box(hdc, ch, s(14), COL_CARD, Some(COL_BORDER));

                draw_text(
                    hdc,
                    "Riwayat Kesehatan Baterai",
                    RectF { l: inner_x, t: s(122), r: inner_x + s(250), b: s(144) },
                    fonts.h2,
                    COL_TEXT,
                    DT_LEFT | DT_VCENTER,
                );
                let rec_badge = format!("{} catatan", app.history.len());
                draw_text(
                    hdc,
                    &rec_badge,
                    RectF { l: inner_x + s(250), t: s(122), r: inner_x + inner_w, b: s(144) },
                    fonts.small_bold,
                    COL_TEXT_SUB,
                    DT_RIGHT | DT_VCENTER,
                );

                // Table header
                let th_r = RectF { l: inner_x, t: s(150), r: inner_x + inner_w, b: s(174) };
                draw_round_box(hdc, th_r, s(6), COL_BTN_IDLE, Some(COL_BORDER));

                let col_date_l = inner_x + s(8);
                let col_date_r = inner_x + s(108);
                let col_full_r = inner_x + s(194);
                let col_des_r = inner_x + s(274);
                let col_hp_r = inner_x + s(344);
                let col_wear_r = inner_x + inner_w - s(8);

                draw_text(hdc, "Tanggal", RectF { l: col_date_l, t: th_r.t, r: col_date_r, b: th_r.b }, fonts.small_bold, COL_TEXT_SUB, DT_LEFT | DT_VCENTER);
                draw_text(hdc, "Penuh", RectF { l: col_date_r, t: th_r.t, r: col_full_r, b: th_r.b }, fonts.small_bold, COL_TEXT_SUB, DT_RIGHT | DT_VCENTER);
                draw_text(hdc, "Desain", RectF { l: col_full_r, t: th_r.t, r: col_des_r, b: th_r.b }, fonts.small_bold, COL_TEXT_SUB, DT_RIGHT | DT_VCENTER);
                draw_text(hdc, "Sehat", RectF { l: col_des_r, t: th_r.t, r: col_hp_r, b: th_r.b }, fonts.small_bold, COL_TEXT_SUB, DT_RIGHT | DT_VCENTER);
                draw_text(hdc, "Aus", RectF { l: col_hp_r, t: th_r.t, r: col_wear_r, b: th_r.b }, fonts.small_bold, COL_TEXT_SUB, DT_RIGHT | DT_VCENTER);

                // Table rows (up to 6 newest records)
                let row_h = s(26);
                let start_row_y = s(178);
                if app.history.is_empty() {
                    draw_text(
                        hdc,
                        "Belum ada catatan. Klik 'Catat Sekarang' untuk mulai merekam.",
                        RectF { l: inner_x, t: start_row_y + s(30), r: inner_x + inner_w, b: start_row_y + s(58) },
                        fonts.small,
                        COL_TEXT_MUTED,
                        DT_CENTER | DT_VCENTER,
                    );
                } else {
                    for (i, rec) in app.history.iter().rev().take(6).enumerate() {
                        let ry = start_row_y + (i as i32) * row_h;
                        let rr = RectF { l: inner_x, t: ry, r: inner_x + inner_w, b: ry + row_h - s(2) };
                        if i % 2 == 1 {
                            draw_round_box(hdc, rr, s(4), rgb(29, 36, 52), None);
                        }
                        let hc = if rec.health_pct >= 85.0 {
                            COL_GREEN
                        } else if rec.health_pct >= 70.0 {
                            COL_ACCENT_HOVER
                        } else if rec.health_pct >= 50.0 {
                            COL_AMBER
                        } else {
                            COL_RED
                        };
                        draw_text(hdc, &rec.date, RectF { l: col_date_l, t: rr.t, r: col_date_r, b: rr.b }, fonts.small, COL_TEXT, DT_LEFT | DT_VCENTER);
                        draw_text(hdc, &format!("{:.1} Wh", rec.full_mwh as f32 / 1000.0), RectF { l: col_date_r, t: rr.t, r: col_full_r, b: rr.b }, fonts.small, COL_TEXT, DT_RIGHT | DT_VCENTER);
                        draw_text(hdc, &format!("{:.1} Wh", rec.designed_mwh as f32 / 1000.0), RectF { l: col_full_r, t: rr.t, r: col_des_r, b: rr.b }, fonts.small, COL_TEXT_SUB, DT_RIGHT | DT_VCENTER);
                        draw_text(hdc, &format!("{:.1}%", rec.health_pct), RectF { l: col_des_r, t: rr.t, r: col_hp_r, b: rr.b }, fonts.small_bold, hc, DT_RIGHT | DT_VCENTER);
                        draw_text(hdc, &format!("{:.1}%", rec.wear_pct), RectF { l: col_hp_r, t: rr.t, r: col_wear_r, b: rr.b }, fonts.small, COL_TEXT_MUTED, DT_RIGHT | DT_VCENTER);
                    }
                }

                // History action buttons
                let log_bg = if app.hover == HitTarget::BtnLogNow { COL_ACCENT_HOVER } else { COL_ACCENT };
                draw_round_box(hdc, app.layout.btn_log_now, s(7), log_bg, None);
                draw_text(hdc, "Catat Sekarang", app.layout.btn_log_now, fonts.small_bold, COL_WHITE, DT_CENTER | DT_VCENTER);

                let csv_bg = if app.hover == HitTarget::BtnOpenCsv { COL_BTN_HOVER } else { COL_BTN_IDLE };
                draw_round_box(hdc, app.layout.btn_open_csv, s(7), csv_bg, Some(COL_BORDER));
                draw_text(hdc, "Buka File CSV", app.layout.btn_open_csv, fonts.small_bold, COL_TEXT, DT_CENTER | DT_VCENTER);

                // CARD B: TABEL & ASISTEN KALIBRASI BATERAI
                let cc = RectF { l: pad, t: s(402), r: w - pad, b: s(654) };
                draw_round_box(hdc, cc, s(14), COL_CARD, Some(COL_BORDER));

                draw_text(
                    hdc,
                    "Kalibrasi Baterai (Tabel 4 Langkah)",
                    RectF { l: inner_x, t: s(412), r: inner_x + s(255), b: s(434) },
                    fonts.h2,
                    COL_TEXT,
                    DT_LEFT | DT_VCENTER,
                );
                let (cal_badge, cal_bg, cal_fg) = if app.cal.active {
                    (format!("LANGKAH {}/4", app.cal.step), COL_AMBER_BG, COL_AMBER)
                } else if !app.cal.last_calibrated_date.is_empty() {
                    (format!("Terakhir: {}", app.cal.last_calibrated_date), COL_GREEN_BG, COL_GREEN)
                } else {
                    ("Belum Pernah".to_string(), COL_BTN_IDLE, COL_TEXT_SUB)
                };
                let cb_pill = RectF { l: inner_x + inner_w - s(134), t: s(411), r: inner_x + inner_w, b: s(433) };
                draw_round_box(hdc, cb_pill, s(9), cal_bg, None);
                draw_text(hdc, &cal_badge, cb_pill, fonts.small_bold, cal_fg, DT_CENTER | DT_VCENTER);

                // Calibration table header
                let cth = RectF { l: inner_x, t: s(440), r: inner_x + inner_w, b: s(464) };
                draw_round_box(hdc, cth, s(6), COL_BTN_IDLE, Some(COL_BORDER));
                let cx1 = inner_x + s(8);
                let cx2 = inner_x + s(112);
                let cx3 = inner_x + s(180);
                let cx4 = inner_x + s(254);
                let cx5 = inner_x + inner_w - s(8);

                draw_text(hdc, "Langkah", RectF { l: cx1, t: cth.t, r: cx2, b: cth.b }, fonts.small_bold, COL_TEXT_SUB, DT_LEFT | DT_VCENTER);
                draw_text(hdc, "Target", RectF { l: cx2, t: cth.t, r: cx3, b: cth.b }, fonts.small_bold, COL_TEXT_SUB, DT_CENTER | DT_VCENTER);
                draw_text(hdc, "Status", RectF { l: cx3, t: cth.t, r: cx4, b: cth.b }, fonts.small_bold, COL_TEXT_SUB, DT_CENTER | DT_VCENTER);
                draw_text(hdc, "Panduan", RectF { l: cx4, t: cth.t, r: cx5, b: cth.b }, fonts.small_bold, COL_TEXT_SUB, DT_LEFT | DT_VCENTER);

                let cur_pct = app.battery.map(|b| b.percent).unwrap_or(0);
                let rows = [
                    (1u8, "1. Isi Penuh", "100%", "Lepas limit & cas"),
                    (2u8, "2. Tahan Penuh", "15-30m", "Biarkan tercolok"),
                    (3u8, "3. Pakai Turun", "<= 15%", "Cabut, pakai turun"),
                    (4u8, "4. Isi Ulang", "100%", "Colok sampai penuh"),
                ];
                let crow_h = s(29);
                let cstart_y = s(468);
                for (i, (step_no, name, target, desc)) in rows.iter().enumerate() {
                    let ry = cstart_y + (i as i32) * crow_h;
                    let rr = RectF { l: inner_x, t: ry, r: inner_x + inner_w, b: ry + crow_h - s(2) };
                    let is_active = app.cal.active && app.cal.step == *step_no;
                    let is_done = (app.cal.active && app.cal.step > *step_no)
                        || (!app.cal.active && !app.cal.last_calibrated_date.is_empty());

                    if is_active {
                        draw_round_box(hdc, rr, s(6), COL_BLUE_BG, Some(COL_ACCENT));
                    } else if i % 2 == 1 {
                        draw_round_box(hdc, rr, s(4), rgb(29, 36, 52), None);
                    }

                    let (st_txt, st_col) = if is_done {
                        ("Selesai", COL_GREEN)
                    } else if is_active {
                        match *step_no {
                            1 if cur_pct >= 100 => ("Siap!", COL_GREEN),
                            3 if cur_pct <= 15 => ("Siap!", COL_GREEN),
                            4 if cur_pct >= 100 => ("Siap!", COL_GREEN),
                            _ => ("Berjalan", COL_ACCENT_HOVER),
                        }
                    } else {
                        ("Menunggu", COL_TEXT_MUTED)
                    };

                    draw_text(hdc, name, RectF { l: cx1, t: rr.t, r: cx2, b: rr.b }, fonts.small_bold, if is_active { COL_TEXT } else { COL_TEXT_SUB }, DT_LEFT | DT_VCENTER);
                    draw_text(hdc, target, RectF { l: cx2, t: rr.t, r: cx3, b: rr.b }, fonts.small, COL_TEXT, DT_CENTER | DT_VCENTER);
                    draw_text(hdc, st_txt, RectF { l: cx3, t: rr.t, r: cx4, b: rr.b }, fonts.small_bold, st_col, DT_CENTER | DT_VCENTER);
                    draw_text(hdc, desc, RectF { l: cx4, t: rr.t, r: cx5, b: rr.b }, fonts.small, COL_TEXT_MUTED, DT_LEFT | DT_VCENTER);
                }

                // Calibration action buttons
                if !app.cal.active {
                    let bg = if app.hover == HitTarget::BtnCalStart { COL_ACCENT_HOVER } else { COL_ACCENT };
                    draw_round_box(hdc, app.layout.btn_cal_start, s(9), bg, None);
                    draw_text(
                        hdc,
                        "Mulai Kalibrasi (Otomatis Set 100%)",
                        app.layout.btn_cal_start,
                        fonts.body_bold,
                        COL_WHITE,
                        DT_CENTER | DT_VCENTER,
                    );
                } else {
                    let next_label = if app.cal.step < 4 {
                        "Lanjut ke Langkah Berikutnya"
                    } else {
                        "Selesai & Kembalikan Batas"
                    };
                    let n_bg = if app.hover == HitTarget::BtnCalNext { COL_ACCENT_HOVER } else { COL_ACCENT };
                    draw_round_box(hdc, app.layout.btn_cal_next, s(9), n_bg, None);
                    draw_text(hdc, next_label, app.layout.btn_cal_next, fonts.body_bold, COL_WHITE, DT_CENTER | DT_VCENTER);

                    let c_bg = if app.hover == HitTarget::BtnCalCancel { COL_RED_BG } else { COL_BTN_IDLE };
                    let c_bd = if app.hover == HitTarget::BtnCalCancel { COL_RED } else { COL_BORDER };
                    let c_fg = if app.hover == HitTarget::BtnCalCancel { COL_RED } else { COL_TEXT_SUB };
                    draw_round_box(hdc, app.layout.btn_cal_cancel, s(9), c_bg, Some(c_bd));
                    draw_text(hdc, "Batalkan", app.layout.btn_cal_cancel, fonts.body_bold, c_fg, DT_CENTER | DT_VCENTER);
                }

                draw_text(
                    hdc,
                    "Disarankan 3-6 bulan sekali agar pembacaan persentase tetap akurat.",
                    RectF { l: inner_x, t: s(635), r: inner_x + inner_w, b: s(650) },
                    fonts.small,
                    COL_TEXT_MUTED,
                    DT_CENTER | DT_VCENTER,
                );
            }

            // --- FOOTER FEEDBACK & BRANDING ---
            draw_text(
                hdc,
                &app.feedback_text,
                RectF { l: pad, t: s(662), r: w - pad, b: s(680) },
                fonts.small,
                app.feedback_color,
                DT_CENTER | DT_VCENTER,
            );
            draw_text(
                hdc,
                "by compastiangroup",
                RectF { l: pad, t: s(682), r: w - pad, b: s(700) },
                fonts.small_bold,
                COL_TEXT_MUTED,
                DT_CENTER | DT_VCENTER,
            );
        });

        BitBlt(hdc_screen, 0, 0, w, h, hdc, 0, 0, SRCCOPY);
        SelectObject(hdc, old_bmp);
        DeleteObject(bmp);
        DeleteDC(hdc);
        EndPaint(hwnd, &ps);
    }
}

fn repaint(hwnd: isize) {
    unsafe {
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
}

fn build_tooltip(cfg: &Config) -> String {
    let bat_part = match get_battery_status() {
        Ok(b) => {
            let st = if !b.ac_connected {
                "Baterai"
            } else if b.is_charging {
                "Cas"
            } else {
                "Stop Cas"
            };
            format!("Baterai {}% ({})", b.percent, st)
        }
        Err(_) => "Baterai ?%".to_string(),
    };
    if cfg.enabled && cfg.limit < 100 {
        format!(
            "StopCharge: {}-{}% | {}",
            cfg.start_limit, cfg.limit, bat_part
        )
    } else {
        format!("StopCharge: Nonaktif | {}", bat_part)
    }
}

fn make_nid(hwnd: isize, tip: &str) -> NotifyIconDataW {
    let mut sz_tip = [0u16; 128];
    let wide = to_wide(tip);
    let copy_len = wide.len().min(sz_tip.len() - 1);
    sz_tip[..copy_len].copy_from_slice(&wide[..copy_len]);

    NotifyIconDataW {
        cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
        h_wnd: hwnd,
        u_id: 1,
        u_flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        u_callback_message: WM_APP_TRAY,
        h_icon: load_app_icon(),
        sz_tip,
        dw_state: 0,
        dw_state_mask: 0,
        sz_info: [0u16; 256],
        u_version: 0,
        sz_info_title: [0u16; 64],
        dw_info_flags: 0,
        guid_item: Guid {
            data1: 0,
            data2: 0,
            data3: 0,
            data4: [0; 8],
        },
        h_balloon_icon: 0,
    }
}

fn add_tray_icon(hwnd: isize) {
    let cfg = load_config();
    let nid = make_nid(hwnd, &build_tooltip(&cfg));
    unsafe {
        Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn update_tray_icon(hwnd: isize) {
    let cfg = load_config();
    let nid = make_nid(hwnd, &build_tooltip(&cfg));
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn remove_tray_icon(hwnd: isize) {
    let nid = make_nid(hwnd, "");
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn apply_saved_limit() {
    let cal = load_calibration_state();
    if cal.active {
        // Selama kalibrasi berjalan, biarkan EC di 100% agar proses kalibrasi tidak terganggu
        let _ = set_charge_limit(100);
        return;
    }

    let mut cfg = load_config();
    if cfg.enabled {
        STATE.with(|st| {
            let mut borrow = st.borrow_mut();
            if let Some(app) = borrow.as_mut() {
                if let Ok((_, changed)) =
                    enforce_smart_charge_limit(cfg.limit, cfg.start_limit, &mut app.holding_stop)
                {
                    if changed {
                        cfg.holding_stop = app.holding_stop;
                        let _ = save_config(&cfg);
                    }
                }
            } else {
                let mut hold = cfg.holding_stop;
                if let Ok((_, changed)) =
                    enforce_smart_charge_limit(cfg.limit, cfg.start_limit, &mut hold)
                {
                    if changed {
                        cfg.holding_stop = hold;
                        let _ = save_config(&cfg);
                    }
                }
            }
        });
    }
}

fn do_log_health_now(hwnd: isize) {
    STATE.with(|st| {
        if let Some(app) = st.borrow_mut().as_mut() {
            app.details = get_battery_details();
            if let Some(d) = app.details.as_ref() {
                match record_health_snapshot(d, true) {
                    Ok(_) => {
                        app.history = load_health_history();
                        app.feedback_text = format!(
                            "Tercatat! Kesehatan baterai hari ini: {:.1}% ({:.1} Wh).",
                            d.health_percent(),
                            d.full_charged_mwh as f32 / 1000.0
                        );
                        app.feedback_color = COL_GREEN;
                    }
                    Err(e) => {
                        app.feedback_text = e;
                        app.feedback_color = COL_RED;
                    }
                }
            } else {
                app.feedback_text = "Gagal membaca data kesehatan baterai.".to_string();
                app.feedback_color = COL_RED;
            }
        }
    });
    repaint(hwnd);
}

fn do_open_health_csv(hwnd: isize) {
    let path = health_history_path();
    if !path.exists() {
        if let Some(d) = get_battery_details() {
            let _ = record_health_snapshot(&d, true);
        }
    }
    let op = to_wide("open");
    let file = to_wide(&path.to_string_lossy());
    unsafe {
        ShellExecuteW(
            hwnd,
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOW,
        );
    }
}

fn do_cal_start(hwnd: isize) {
    let _ = set_charge_limit(100);
    STATE.with(|st| {
        if let Some(app) = st.borrow_mut().as_mut() {
            let cal = CalibrationState {
                active: true,
                step: 1,
                last_calibrated_date: app.cal.last_calibrated_date.clone(),
                saved_enabled: app.cfg.enabled,
                saved_limit: app.cfg.limit,
                saved_start_limit: app.cfg.start_limit,
            };
            let _ = save_calibration_state(&cal);
            app.cal = cal;
            app.feedback_text =
                "Kalibrasi dimulai (Langkah 1/4): Cas laptop hingga 100% penuh.".to_string();
            app.feedback_color = COL_ACCENT_HOVER;
        }
    });
    update_tray_icon(hwnd);
    repaint(hwnd);
}

fn do_cal_next(hwnd: isize) {
    STATE.with(|st| {
        if let Some(app) = st.borrow_mut().as_mut() {
            if app.cal.step < 4 {
                app.cal.step += 1;
                let _ = save_calibration_state(&app.cal);
                app.feedback_text = match app.cal.step {
                    2 => "Langkah 2/4: Biarkan tercolok di 100% selama 15-30 menit.".to_string(),
                    3 => "Langkah 3/4: Cabut charger & pakai laptop sampai baterai <= 15%.".to_string(),
                    _ => "Langkah 4/4: Colok charger lagi & isi penuh hingga 100%.".to_string(),
                };
                app.feedback_color = COL_ACCENT_HOVER;
            } else {
                // Selesai kalibrasi: simpan tanggal, catat kesehatan terbaru, kembalikan batas cas!
                let today = today_date_string();
                let restored_cfg = Config {
                    enabled: app.cal.saved_enabled && app.cal.saved_limit < 100,
                    limit: app.cal.saved_limit,
                    start_limit: app.cal.saved_start_limit,
                    holding_stop: false,
                };
                app.cal.active = false;
                app.cal.step = 0;
                app.cal.last_calibrated_date = today;
                let _ = save_calibration_state(&app.cal);
                let _ = save_config(&restored_cfg);
                app.cfg = restored_cfg;
                app.selected_limit = restored_cfg.limit;
                app.selected_start_limit = restored_cfg.start_limit;
                app.holding_stop = false;

                if restored_cfg.enabled {
                    let _ = enforce_smart_charge_limit(
                        restored_cfg.limit,
                        restored_cfg.start_limit,
                        &mut app.holding_stop,
                    );
                }

                app.details = get_battery_details();
                if let Some(d) = app.details.as_ref() {
                    let _ = record_health_snapshot(d, true);
                    app.history = load_health_history();
                }

                app.feedback_text =
                    "Kalibrasi selesai! Riwayat dicatat & batas cas dikembalikan.".to_string();
                app.feedback_color = COL_GREEN;
            }
        }
    });
    update_tray_icon(hwnd);
    repaint(hwnd);
}

fn do_cal_cancel(hwnd: isize) {
    STATE.with(|st| {
        if let Some(app) = st.borrow_mut().as_mut() {
            let restored_cfg = Config {
                enabled: app.cal.saved_enabled && app.cal.saved_limit < 100,
                limit: app.cal.saved_limit,
                start_limit: app.cal.saved_start_limit,
                holding_stop: false,
            };
            app.cal.active = false;
            app.cal.step = 0;
            let _ = save_calibration_state(&app.cal);
            let _ = save_config(&restored_cfg);
            app.cfg = restored_cfg;
            app.holding_stop = false;
            if restored_cfg.enabled {
                let _ = enforce_smart_charge_limit(
                    restored_cfg.limit,
                    restored_cfg.start_limit,
                    &mut app.holding_stop,
                );
            }
            app.feedback_text = "Kalibrasi dibatalkan. Pengaturan sebelumnya dikembalikan.".to_string();
            app.feedback_color = COL_AMBER;
        }
    });
    update_tray_icon(hwnd);
    repaint(hwnd);
}

fn do_fix_asus_conflict(hwnd: isize) {
    let op = to_wide("runas");
    let file = to_wide("cmd.exe");
    let params = to_wide("/c sc stop ASUSOptimization & sc config ASUSOptimization start= disabled");
    unsafe {
        ShellExecuteW(
            hwnd,
            op.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            std::ptr::null(),
            SW_HIDE,
        );
    }
    STATE.with(|st| {
        if let Some(app) = st.borrow_mut().as_mut() {
            app.feedback_text =
                "Menonaktifkan konflik ASUSOptimization... Tunggu beberapa detik.".to_string();
            app.feedback_color = COL_AMBER;
        }
    });
    repaint(hwnd);
}

fn do_apply_limit(hwnd: isize, override_limit: Option<u8>, force_autostart: Option<bool>) {
    STATE.with(|st| {
        let mut borrow = st.borrow_mut();
        let Some(app) = borrow.as_mut() else { return; };

        let limit = override_limit.unwrap_or(app.selected_limit).clamp(MIN_LIMIT, MAX_LIMIT);
        app.selected_limit = limit;
        app.clamp_start_limit();
        let start_limit = app.selected_start_limit;
        let autostart = force_autostart.unwrap_or(app.autostart_checked);

        match enforce_smart_charge_limit(limit, start_limit, &mut app.holding_stop) {
            Ok(_) => {
                let cfg = Config {
                    enabled: limit < 100,
                    limit,
                    start_limit,
                    holding_stop: app.holding_stop,
                };
                let _ = save_config(&cfg);
                let _ = set_autostart(autostart && limit < 100);
                app.cfg = cfg;
                app.autostart_checked = autostart;
                app.refresh_telemetry();
                if app.asus_opt_conflict && limit < 100 {
                    app.feedback_text = format!(
                        "Batas {start_limit}-{limit}% disimpan — klik 'Matikan Konflik' agar tidak direset!"
                    );
                    app.feedback_color = COL_AMBER;
                } else if limit >= 100 {
                    app.feedback_text = "Cas penuh 100% aktif (batas stop nonaktif).".to_string();
                    app.feedback_color = COL_AMBER;
                } else if app.holding_stop {
                    app.feedback_text = format!(
                        "STOP aktif! Menunggu baterai turun di bawah {start_limit}% baru cas lagi."
                    );
                    app.feedback_color = COL_GREEN;
                } else {
                    app.feedback_text = format!(
                        "Aktif! Mengisi sampai {limit}%, lalu tunggu turun < {start_limit}%."
                    );
                    app.feedback_color = COL_GREEN;
                }
            }
            Err(e) => {
                app.feedback_text = format!("Gagal: {e}");
                app.feedback_color = COL_RED;
                app.refresh_telemetry();
            }
        }
    });

    update_tray_icon(hwnd);
    repaint(hwnd);
}

fn do_disable_limit(hwnd: isize) {
    let _ = set_charge_limit(100);
    let prev_start = STATE
        .with(|st| st.borrow().as_ref().map(|a| a.selected_start_limit))
        .unwrap_or(50);
    let cfg = Config {
        enabled: false,
        limit: 100,
        start_limit: prev_start,
        holding_stop: false,
    };
    let _ = save_config(&cfg);
    let _ = set_autostart(false);

    STATE.with(|st| {
        if let Some(app) = st.borrow_mut().as_mut() {
            app.cfg = cfg;
            app.selected_limit = 100;
            app.holding_stop = false;
            app.autostart_checked = false;
            app.feedback_text = "Batas cas dimatikan (100% Full) & Auto-start nonaktif.".to_string();
            app.feedback_color = COL_AMBER;
            app.refresh_telemetry();
        }
    });

    update_tray_icon(hwnd);
    repaint(hwnd);
}

fn restore_and_focus(hwnd: isize) {
    STATE.with(|st| {
        if let Some(app) = st.borrow_mut().as_mut() {
            app.refresh_telemetry();
        }
    });
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
    repaint(hwnd);
}

fn show_tray_menu(hwnd: isize) {
    let cfg = load_config();
    let status_text = match get_battery_status() {
        Ok(b) => format!("Baterai: {}% | Batas: {}%", b.percent, cfg.limit),
        Err(_) => format!("Batas Cas: {}%", cfg.limit),
    };

    unsafe {
        let menu = CreatePopupMenu();
        if menu == 0 {
            return;
        }

        let w_header = to_wide(&status_text);
        AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w_header.as_ptr());

        let w_open = to_wide("Buka Jendela StopCharge");
        AppendMenuW(menu, MF_STRING, IDM_TRAY_OPEN, w_open.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

        for (id, val, label) in [
            (IDM_TRAY_60, 60u8, "Set Batas 60%"),
            (IDM_TRAY_80, 80u8, "Set Batas 80%"),
            (IDM_TRAY_90, 90u8, "Set Batas 90%"),
            (IDM_TRAY_100, 100u8, "Set Batas 100% (Full)"),
        ] {
            let flags = if cfg.enabled && cfg.limit == val {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING
            };
            let w = to_wide(label);
            AppendMenuW(menu, flags, id, w.as_ptr());
        }

        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        let w_exit = to_wide("Keluar Sepenuhnya");
        AppendMenuW(menu, MF_STRING, IDM_TRAY_EXIT, w_exit.as_ptr());

        let mut pt = Point { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        PostMessageW(hwnd, 0, 0, 0);
        DestroyMenu(menu);
    }
}

fn mouse_xy(l_param: isize) -> (i32, i32) {
    let x = (l_param & 0xFFFF) as i16 as i32;
    let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
    (x, y)
}

unsafe extern "system" fn wnd_proc(
    hwnd: isize,
    msg: u32,
    w_param: usize,
    l_param: isize,
) -> isize {
    let tb_msg = TASKBAR_CREATED_MSG.load(Ordering::Relaxed);
    if tb_msg != 0 && msg == tb_msg {
        add_tray_icon(hwnd);
        return 0;
    }

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint_ui(hwnd);
            0
        }
        WM_SETCURSOR => {
            if (l_param & 0xFFFF) == HTCLIENT {
                let interactive = STATE.with(|st| {
                    st.borrow()
                        .as_ref()
                        .map(|a| a.hover != HitTarget::None || a.dragging_slider)
                        .unwrap_or(false)
                });
                let cur = if interactive { IDC_HAND } else { IDC_ARROW };
                SetCursor(LoadCursorW(0, cur as *const u16));
                return 1;
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_MOUSEMOVE => {
            let (x, y) = mouse_xy(l_param);
            let mut need_repaint = false;
            STATE.with(|st| {
                let mut borrow = st.borrow_mut();
                let Some(app) = borrow.as_mut() else { return; };

                if !app.tracking_mouse {
                    let mut tme = TrackMouseEventStruct {
                        cb_size: std::mem::size_of::<TrackMouseEventStruct>() as u32,
                        dw_flags: TME_LEAVE,
                        hwnd_track: hwnd,
                        dw_hover_time: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    app.tracking_mouse = true;
                }

                if app.dragging_slider {
                    let v = app.limit_from_x(x);
                    if v != app.selected_limit {
                        app.selected_limit = v;
                        app.clamp_start_limit();
                        need_repaint = true;
                    }
                } else {
                    let hit = app.layout.hit_test(
                        x,
                        y,
                        app.active_tab,
                        app.asus_opt_conflict,
                        app.cal.active,
                    );
                    if hit != app.hover {
                        app.hover = hit;
                        need_repaint = true;
                    }
                }
            });
            if need_repaint {
                repaint(hwnd);
            }
            0
        }
        WM_MOUSELEAVE => {
            STATE.with(|st| {
                if let Some(app) = st.borrow_mut().as_mut() {
                    app.tracking_mouse = false;
                    if !app.dragging_slider && app.hover != HitTarget::None {
                        app.hover = HitTarget::None;
                    }
                }
            });
            repaint(hwnd);
            0
        }
        WM_LBUTTONDOWN => {
            let (x, y) = mouse_xy(l_param);
            let mut action = HitTarget::None;
            STATE.with(|st| {
                let mut borrow = st.borrow_mut();
                let Some(app) = borrow.as_mut() else { return; };
                let hit = app.layout.hit_test(
                    x,
                    y,
                    app.active_tab,
                    app.asus_opt_conflict,
                    app.cal.active,
                );
                match hit {
                    HitTarget::TabControl => {
                        app.active_tab = ActiveTab::Control;
                        app.hover = HitTarget::None;
                    }
                    HitTarget::TabHistory => {
                        app.active_tab = ActiveTab::History;
                        app.history = load_health_history();
                        app.hover = HitTarget::None;
                    }
                    HitTarget::Preset60 => {
                        app.selected_limit = 60;
                        app.clamp_start_limit();
                    }
                    HitTarget::Preset80 => {
                        app.selected_limit = 80;
                        app.clamp_start_limit();
                    }
                    HitTarget::Preset90 => {
                        app.selected_limit = 90;
                        app.clamp_start_limit();
                    }
                    HitTarget::Preset100 => {
                        app.selected_limit = 100;
                        app.clamp_start_limit();
                    }
                    HitTarget::Minus => {
                        app.selected_limit = app.selected_limit.saturating_sub(1).max(MIN_LIMIT);
                        app.clamp_start_limit();
                    }
                    HitTarget::Plus => {
                        app.selected_limit = (app.selected_limit + 1).min(MAX_LIMIT);
                        app.clamp_start_limit();
                    }
                    HitTarget::Slider => {
                        app.dragging_slider = true;
                        app.selected_limit = app.limit_from_x(x);
                        app.clamp_start_limit();
                        SetCapture(hwnd);
                    }
                    HitTarget::StartMinus => {
                        app.selected_start_limit = app
                            .selected_start_limit
                            .saturating_sub(5)
                            .max(MIN_START_LIMIT);
                        app.clamp_start_limit();
                    }
                    HitTarget::StartPlus => {
                        app.selected_start_limit = app.selected_start_limit.saturating_add(5);
                        app.clamp_start_limit();
                    }
                    HitTarget::ToggleAutostart => {
                        app.autostart_checked = !app.autostart_checked;
                    }
                    HitTarget::BtnFixConflict
                    | HitTarget::BtnApply
                    | HitTarget::BtnDisable
                    | HitTarget::BtnLogNow
                    | HitTarget::BtnOpenCsv
                    | HitTarget::BtnCalStart
                    | HitTarget::BtnCalNext
                    | HitTarget::BtnCalCancel => {
                        action = hit;
                    }
                    HitTarget::None => {}
                }
            });

            match action {
                HitTarget::BtnFixConflict => do_fix_asus_conflict(hwnd),
                HitTarget::BtnApply => do_apply_limit(hwnd, None, None),
                HitTarget::BtnDisable => do_disable_limit(hwnd),
                HitTarget::BtnLogNow => do_log_health_now(hwnd),
                HitTarget::BtnOpenCsv => do_open_health_csv(hwnd),
                HitTarget::BtnCalStart => do_cal_start(hwnd),
                HitTarget::BtnCalNext => do_cal_next(hwnd),
                HitTarget::BtnCalCancel => do_cal_cancel(hwnd),
                _ => repaint(hwnd),
            }
            0
        }
        WM_LBUTTONUP => {
            let was_dragging = STATE.with(|st| {
                if let Some(app) = st.borrow_mut().as_mut() {
                    let d = app.dragging_slider;
                    app.dragging_slider = false;
                    d
                } else {
                    false
                }
            });
            if was_dragging {
                ReleaseCapture();
                repaint(hwnd);
            }
            0
        }
        WM_COMMAND => {
            let id = w_param & 0xFFFF;
            match id {
                IDM_TRAY_OPEN => restore_and_focus(hwnd),
                IDM_TRAY_60 => do_apply_limit(hwnd, Some(60), Some(true)),
                IDM_TRAY_80 => do_apply_limit(hwnd, Some(80), Some(true)),
                IDM_TRAY_90 => do_apply_limit(hwnd, Some(90), Some(true)),
                IDM_TRAY_100 => do_apply_limit(hwnd, Some(100), Some(true)),
                IDM_TRAY_EXIT => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_APP_SHOW => {
            restore_and_focus(hwnd);
            0
        }
        WM_APP_RELOAD => {
            apply_saved_limit();
            STATE.with(|st| {
                if let Some(app) = st.borrow_mut().as_mut() {
                    app.refresh_telemetry();
                }
            });
            update_tray_icon(hwnd);
            repaint(hwnd);
            0
        }
        WM_APP_QUIT => {
            DestroyWindow(hwnd);
            0
        }
        WM_APP_TRAY => {
            let ev = (l_param as u32) & 0xFFFF;
            if ev == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            } else if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                restore_and_focus(hwnd);
            }
            0
        }
        WM_POWERBROADCAST => {
            if matches!(
                w_param,
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND | PBT_APMPOWERSTATUSCHANGE
            ) {
                apply_saved_limit();
                STATE.with(|st| {
                    if let Some(app) = st.borrow_mut().as_mut() {
                        app.refresh_telemetry();
                    }
                });
                update_tray_icon(hwnd);
                repaint(hwnd);
            }
            1
        }
        WM_TIMER => {
            match w_param {
                TIMER_BOOT_RETRY_1 => {
                    KillTimer(hwnd, TIMER_BOOT_RETRY_1);
                    apply_saved_limit();
                }
                TIMER_BOOT_RETRY_2 => {
                    KillTimer(hwnd, TIMER_BOOT_RETRY_2);
                    apply_saved_limit();
                }
                TIMER_REFRESH => {
                    let count = TICK_COUNTER.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
                    let cfg = load_config();
                    // Evaluasi hysteresis tiap 5 detik selama aktif agar akurat saat mencapai Stop maupun turun < Start.
                    if (cfg.enabled && cfg.limit < 100) || count % 12 == 0 {
                        apply_saved_limit();
                    }
                }
                _ => {}
            }
            STATE.with(|st| {
                if let Some(app) = st.borrow_mut().as_mut() {
                    app.refresh_telemetry();
                }
            });
            update_tray_icon(hwnd);
            repaint(hwnd);
            0
        }
        WM_CLOSE => {
            let cfg = load_config();
            if cfg.enabled {
                ShowWindow(hwnd, SW_HIDE);
            } else {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_BOOT_RETRY_1);
            KillTimer(hwnd, TIMER_BOOT_RETRY_2);
            KillTimer(hwnd, TIMER_REFRESH);
            remove_tray_icon(hwnd);
            STATE.with(|st| {
                if let Some(app) = st.borrow_mut().as_mut() {
                    if let Some(fonts) = app.fonts.take() {
                        fonts.destroy();
                    }
                }
            });
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let background_mode = args.iter().any(|a| a == "--background");

    let mutex_name = to_wide(r"Local\StopChargeASUSAppMutex");
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr()) };
    if mutex == 0 {
        return;
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if !background_mode {
            focus_existing_app();
        }
        unsafe {
            CloseHandle(mutex);
        }
        return;
    }

    apply_saved_limit();

    unsafe {
        SetProcessDPIAware();

        let tb = to_wide("TaskbarCreated");
        TASKBAR_CREATED_MSG.store(RegisterWindowMessageW(tb.as_ptr()), Ordering::Relaxed);

        let dpi = get_system_dpi();
        STATE.with(|st| {
            let mut app = AppState::new(dpi);
            app.fonts = Some(Fonts::new(dpi));
            *st.borrow_mut() = Some(app);
        });

        let h_instance = GetModuleHandleW(std::ptr::null());
        let class_name = to_wide(APP_CLASS_NAME);
        let window_title = to_wide(APP_WINDOW_TITLE);

        let wc = WndClassW {
            style: 0,
            lpfn_wnd_proc: wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance,
            h_icon: load_app_icon(),
            h_cursor: LoadCursorW(0, IDC_ARROW as *const u16),
            hbr_background: 0,
            lpsz_menu_name: std::ptr::null(),
            lpsz_class_name: class_name.as_ptr(),
        };

        RegisterClassW(&wc);

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut rect = Rect {
            left: 0,
            top: 0,
            right: scale(WIN_LOGICAL_W, dpi),
            bottom: scale(WIN_LOGICAL_H, dpi),
        };
        AdjustWindowRectEx(&mut rect, style, 0, 0);

        let win_w = rect.right - rect.left;
        let win_h = rect.bottom - rect.top;
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let pos_x = (screen_w - win_w) / 2;
        let pos_y = (screen_h - win_h) / 2;

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_title.as_ptr(),
            style,
            pos_x,
            pos_y,
            win_w,
            win_h,
            0,
            0,
            h_instance,
            std::ptr::null(),
        );

        if hwnd != 0 {
            // Aktifkan Windows 11 Dark Title Bar
            enable_dark_title_bar(hwnd);

            add_tray_icon(hwnd);

            if !background_mode {
                ShowWindow(hwnd, SW_SHOW);
                UpdateWindow(hwnd);
            }

            SetTimer(hwnd, TIMER_BOOT_RETRY_1, 5_000, std::ptr::null());
            SetTimer(hwnd, TIMER_BOOT_RETRY_2, 15_000, std::ptr::null());
            SetTimer(hwnd, TIMER_REFRESH, 5_000, std::ptr::null());

            let mut msg = Msg {
                hwnd: 0,
                message: 0,
                w_param: 0,
                l_param: 0,
                time: 0,
                pt: Point { x: 0, y: 0 },
                l_private: 0,
            };

            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        CloseHandle(mutex);
    }
}
