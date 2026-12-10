//! Platforma özgü işler: tek örnek, genel kısayol (varsayılan F9), tepsi simgesi, pencereyi
//! göster/gizle/konumla, DWM köşe yuvarlatma, oturum açılışında başlatma, Geri Dönüşüm Kutusu.
//! Windows dışında yalnızca egui görünüm komutlarıyla basit karşılıklar vardır (geliştirme/deneme için).

use eframe::egui;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};

static CTX: OnceLock<egui::Context> = OnceLock::new();
/// Pencere gösterildi (uygulama durumu sıfırlansın, arama kutusu odaklansın).
static SHOWN: AtomicBool = AtomicBool::new(false);
/// Tepsi menüsünden "Ayarlar".
static OPEN_SETTINGS: AtomicBool = AtomicBool::new(false);
static HOTKEY_OK: AtomicBool = AtomicBool::new(true);
/// Kısayol kaydı sonucu: 0 = bekliyor, 1 = tamam, 2 = başarısız.
static HK_RESULT: AtomicI32 = AtomicI32::new(1);
static HK_MODS: AtomicU32 = AtomicU32::new(0);
static HK_VK: AtomicU32 = AtomicU32::new(crate::config::VK_F9);
/// Arayüz iş parçacığının son kare zamanı (ms) — bekçi için.
static HEARTBEAT: AtomicU64 = AtomicU64::new(0);
/// Son "göster" isteği zamanı (ms); 0 = bekleyen yok.
static SHOW_AT: AtomicU64 = AtomicU64::new(0);
/// Tek doğruluk kaynağı: pencere görünür olmalı mı (göster/gizle bunu ayarlar; bekçi buna uyar).
#[cfg(windows)]
static WANT_VISIBLE: AtomicBool = AtomicBool::new(false);
/// Son gösterme (kısayol/tepsi iş parçacığı saatine göre, ms).
#[cfg(windows)]
static LAST_SHOW_MS: AtomicU64 = AtomicU64::new(0);
/// Son kısayol işleme zamanı (ms) — çift WM_HOTKEY'e karşı 250 ms sıçrama önleme.
#[cfg(windows)]
static LAST_HOTKEY_MS: AtomicU64 = AtomicU64::new(0);
/// Kısayol/tepsi iş parçacığı başlatıldı mı (bir kez).
static STARTED: AtomicBool = AtomicBool::new(false);

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn take_shown() -> bool {
    SHOWN.swap(false, Ordering::SeqCst)
}

/// Explorer sağ tık menüsünden (ya da ikinci örnekten) gelen "bu yolu aç" isteği.
static PENDING_OPEN: Mutex<Option<String>> = Mutex::new(None);

/// Yol açma isteği bırak (arayüz bir sonraki karede o klasöre gider). Önce pencere gösterilmeli:
/// gösterme arayüzü sıfırladığı için istek ondan sonra işlenir.
pub fn request_open(path: String) {
    if let Ok(mut g) = PENDING_OPEN.lock() {
        *g = Some(path);
    }
    repaint();
}

pub fn take_open() -> Option<String> {
    PENDING_OPEN.lock().ok().and_then(|mut g| g.take())
}

pub fn take_open_settings() -> bool {
    OPEN_SETTINGS.swap(false, Ordering::SeqCst)
}

pub fn hotkey_ok() -> bool {
    HOTKEY_OK.load(Ordering::SeqCst)
}

/// Her karede çağrılır: arayüz canlı.
pub fn heartbeat() {
    HEARTBEAT.store(now_ms(), Ordering::Relaxed);
    SHOW_AT.store(0, Ordering::Relaxed);
}

fn repaint() {
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}

pub const WINDOW_TITLE: &str = "Fastplorer";

/// Kilit durumu (arayüzden yazılır; F9/tepsi iş parçacığı okur).
static LOCKED: AtomicBool = AtomicBool::new(false);

pub fn set_locked(on: bool) {
    LOCKED.store(on, Ordering::SeqCst);
}

#[allow(dead_code)] // yalnızca Windows'ta (win::toggle) ve testlerde kullanılır
pub fn is_locked() -> bool {
    LOCKED.load(Ordering::SeqCst)
}

/// F9 / tepsi tıklaması ne yapmalı?
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum ToggleAct {
    Hide,
    Show,
}

/// Karar gerçek pencere durumundan verilir.
/// * Kilitliyken: görünür pencere odakta olsun olmasın gizlenir (kilitli pencere odak kaybında
///   gizlenmediği için "görünür ama ön planda değil" olağan bir durumdur; burada "göster"
///   demek pencereyi yeniden başlatıp sıfırlar ve ikinci bir F9 gerektirirdi).
/// * Kilitsizken: görünür VE ön plandaysa gizle; görünür ama ön planda değilse (ön plan kilidi
///   odağı vermedi) öne getir.
#[allow(dead_code)] // yalnızca Windows'ta (win::toggle) ve testlerde kullanılır
pub fn toggle_decision(visible: bool, foreground: bool, locked: bool) -> ToggleAct {
    if visible && (foreground || locked) { ToggleAct::Hide } else { ToggleAct::Show }
}

/// Pencerenin çalışma alanı içinde kalması için sol-üst köşeyi sıkıştır (monitör ayrılmışsa
/// ya da pencere ekran dışında kaldıysa). Pencere alandan büyükse sol-üste hizalanır.
#[allow(dead_code)] // yalnızca Windows'ta (win::place) ve testlerde kullanılır
pub fn clamp_to_work(x: i32, y: i32, w: i32, h: i32, work: (i32, i32, i32, i32)) -> (i32, i32) {
    let (l, t, r, b) = work;
    let cx = if w >= r - l { l } else { x.clamp(l, r - w) };
    let cy = if h >= b - t { t } else { y.clamp(t, b - h) };
    (cx, cy)
}

/// Kilitsizken gösterimde: imlecin arama çubuğunun solundaki simgenin (büyüteç) üstüne gelmesi
/// için pencerenin sol-üst köşesi (fiziksel piksel). İmleç ile sol-üst arasındaki mesafe
/// `SEARCH_ICON_OFFSET` mantıksal nokta × hedef monitörün DPI ölçeği. Sonuç, imlecin bulunduğu
/// monitörün çalışma alanına (görev çubuğu hariç) tamamen sığacak şekilde sıkıştırılır.
#[allow(dead_code)] // yalnızca Windows'ta (win::place) ve testlerde kullanılır
pub fn place_at_cursor(cursor: (i32, i32), w: i32, h: i32, dpi: i32, work: (i32, i32, i32, i32)) -> (i32, i32) {
    let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
    let ox = (SEARCH_ICON_OFFSET.0 * scale).round() as i32;
    let oy = (SEARCH_ICON_OFFSET.1 * scale).round() as i32;
    clamp_to_work(cursor.0 - ox, cursor.1 - oy, w, h, work)
}

/// Büyüteç / tutamaç simgesinin merkezi (nokta): panel.left()+28, SEARCH_H/2 = 28.
pub const SEARCH_ICON_OFFSET: (f32, f32) = (26.0, 28.0);

/// Ana pencere her gizlendiğinde artar (arayüz açık menüyü kapatır).
static HIDE_EPOCH: AtomicU64 = AtomicU64::new(0);

pub fn hide_epoch() -> u64 {
    HIDE_EPOCH.load(Ordering::SeqCst)
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::sync::atomic::AtomicIsize;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::{AttachThreadInput, CreateMutexW, GetCurrentProcessId, GetCurrentThreadId};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, SetFocus, UnregisterHotKey};
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    pub const TRAY_CLASS: &str = "fastplorer_tray_window";
    const WM_TRAY: u32 = WM_APP + 1;
    const WM_SHOW_REQ: u32 = WM_APP + 2;
    const WM_SET_HOTKEY: u32 = WM_APP + 3;
    /// Kurulum: çalışan örneğe çıkmasını söyler (bin kopyası güncellenecek).
    const WM_QUIT_REQ: u32 = WM_APP + 21;
    const WM_SUSPEND_HOTKEY: u32 = WM_APP + 4;
    /// WM_COPYDATA ile gelen "yolu aç" isteğinin işareti ("FPOP").
    const COPY_OPEN: usize = 0x4650_4F50;

    /// COPYDATASTRUCT (WM_COPYDATA).
    #[repr(C)]
    struct CopyData {
        dw_data: usize,
        cb_data: u32,
        lp_data: *const core::ffi::c_void,
    }
    const HOTKEY_ID: i32 = 1;
    const TIMER_WATCHDOG: usize = 7;
    const TIMER_FOREGROUND: usize = 8;
    /// Açılışta kısayol/tepsi yeniden deneme zamanlayıcısı (2 sn).
    const TIMER_RETRY: usize = 9;
    /// Ön plana alma yeniden deneme sayacı (50 ms aralıkla).
    static FG_RETRIES: AtomicI32 = AtomicI32::new(0);

    static MAIN: AtomicIsize = AtomicIsize::new(0);
    static TRAY: AtomicIsize = AtomicIsize::new(0);
    static TASKBAR_CREATED: AtomicI32 = AtomicI32::new(0);
    // Pencere boyutu (fiziksel piksel)
    /// Kullanıcı kilitliyken pencereyi sürükleyip bıraktıysa: son sol-üst konum (fiziksel piksel).
    /// Oturum boyunca (yeniden başlatmaya kadar) kalır; varken gösterimde ortalama/çapa uygulanmaz.
    static USER_POS: AtomicBool = AtomicBool::new(false);
    static USER_X: AtomicI32 = AtomicI32::new(0);
    static USER_Y: AtomicI32 = AtomicI32::new(0);
    /// Şu anki yerleşim: kilitsiz gösterimde hesaplanan "imleçte" sol-üst (fiziksel piksel) ve
    /// hedef monitörün DPI'ı. Boyut değişince (liste uzar/kısalır) sol-üst sabit kalır.
    static CURSOR_POS: AtomicBool = AtomicBool::new(false);
    static CURSOR_X: AtomicI32 = AtomicI32::new(0);
    static CURSOR_Y: AtomicI32 = AtomicI32::new(0);
    static CURSOR_DPI: AtomicI32 = AtomicI32::new(96);
    /// Sürükleme başladı, bırakılınca konum kaydedilecek.
    static DRAGGING: AtomicBool = AtomicBool::new(false);
    static W: AtomicI32 = AtomicI32::new(0);
    static H: AtomicI32 = AtomicI32::new(0);

    pub fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// Tek örnek: zaten çalışıyorsa (gerekirse) ona "göster" der ve false döner. Asla hata göstermez.
    /// `wait`: yeniden başlatma denemesi — önceki örnek kapanırken muteksi bırakması beklenir.
    pub fn single_instance(signal: bool, wait: bool, open: Option<&str>) -> bool {
        unsafe {
            let name = wide("Local\\Fastplorer-single-instance");
            let mut h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if wait {
                // en fazla ~20 sn: önceki örnek çıkınca muteks serbest kalır
                for _ in 0..40 {
                    if h.is_null() || GetLastError() != ERROR_ALREADY_EXISTS {
                        break;
                    }
                    CloseHandle(h);
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
                }
            }
            if h.is_null() {
                // muteks oluşturulamadı: yine de çalış (tek örnek denetimi olmadan)
                crate::startup::log("tek örnek kilidi oluşturulamadı; denetimsiz devam");
                return true;
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                if signal {
                    // ilk örnek henüz tepsi penceresini açmamış olabilir: kısa süre bekle
                    let cls = wide(TRAY_CLASS);
                    for _ in 0..30 {
                        let w = FindWindowW(cls.as_ptr(), std::ptr::null());
                        if !w.is_null() {
                            // ilk örneğin öne gelebilmesi için izin ver
                            let mut pid = 0u32;
                            GetWindowThreadProcessId(w, &mut pid);
                            if pid != 0 {
                                AllowSetForegroundWindow(pid);
                            }
                            match open {
                                // yol: WM_COPYDATA (eşzamanlı; ilk örnek gösterir ve o klasöre gider)
                                Some(p) => {
                                    let data: Vec<u16> = p.encode_utf16().collect();
                                    let cds = CopyData { dw_data: COPY_OPEN, cb_data: (data.len() * 2) as u32, lp_data: data.as_ptr() as *const _ };
                                    let mut res: usize = 0;
                                    SendMessageTimeoutW(w, WM_COPYDATA, 0, &cds as *const CopyData as LPARAM, SMTO_ABORTIFHUNG, 5000, &mut res);
                                }
                                None => {
                                    PostMessageW(w, WM_SHOW_REQ, 0, 0);
                                }
                            }
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                }
                crate::startup::log(if signal { "zaten çalışıyor: açık olana \"göster\" denildi, çıkılıyor" } else { "zaten çalışıyor: çıkılıyor" });
                CloseHandle(h);
                return false;
            }
            // tutamaç işlem boyunca açık kalır
            let _ = h;
        }
        true
    }

    unsafe extern "system" fn enum_cb(h: HWND, lp: LPARAM) -> i32 {
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, &mut pid);
            if pid != GetCurrentProcessId() {
                return 1;
            }
            let mut cls = [0u16; 64];
            let n = GetClassNameW(h, cls.as_mut_ptr(), 64);
            if String::from_utf16_lossy(&cls[..n.max(0) as usize]) == TRAY_CLASS {
                return 1;
            }
            let mut t = [0u16; 64];
            let n = GetWindowTextW(h, t.as_mut_ptr(), 64);
            if String::from_utf16_lossy(&t[..n.max(0) as usize]) == WINDOW_TITLE {
                *(lp as *mut isize) = h as isize;
                return 0;
            }
            1
        }
    }

    pub fn main_hwnd() -> HWND {
        let cur = MAIN.load(Ordering::SeqCst);
        if cur != 0 && unsafe { IsWindow(cur as HWND) } != 0 {
            return cur as HWND;
        }
        let mut found: isize = 0;
        unsafe {
            EnumWindows(Some(enum_cb), &mut found as *mut isize as LPARAM);
        }
        if found != 0 {
            MAIN.store(found, Ordering::SeqCst);
            round_corners(found as HWND);
        }
        found as HWND
    }

    /// Windows 11: DWM ile yuvarlak köşeler (Windows 10'da çağrı başarısız olur → kare köşeler).
    fn round_corners(h: HWND) {
        const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
        const DWMWCP_ROUND: u32 = 2;
        unsafe {
            let pref = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE as _, &pref as *const u32 as *const _, 4);
        }
    }

    pub fn is_visible() -> bool {
        let h = main_hwnd();
        !h.is_null() && unsafe { IsWindowVisible(h) != 0 }
    }

    /// Her (kilitsiz, gizliyken) gösterişte: imleci oku, imlecin monitörünün çalışma alanı ve DPI'ı
    /// ile "imleçte" sol-üst konumu hesapla.
    fn compute_cursor_pos() {
        unsafe {
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            let work = if GetMonitorInfoW(mon, &mut mi) != 0 {
                let r = mi.rcWork;
                (r.left, r.top, r.right, r.bottom)
            } else {
                (0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
            };
            let (mut dx, mut dy) = (96u32, 96u32);
            let dpi = if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) == 0 && dx > 0 { dx as i32 } else { 96 };
            // pencere boyutu: şu anki pencere DPI'ından hedef monitör DPI'ına ölçekle
            let h = main_hwnd();
            let (mut w, mut hh) = (W.load(Ordering::SeqCst), H.load(Ordering::SeqCst));
            let wdpi = if h.is_null() { 0 } else { GetDpiForWindow(h) as i32 };
            if wdpi > 0 && wdpi != dpi {
                w = w * dpi / wdpi;
                hh = hh * dpi / wdpi;
            }
            let (x, y) = place_at_cursor((pt.x, pt.y), w, hh, dpi, work);
            CURSOR_X.store(x, Ordering::SeqCst);
            CURSOR_Y.store(y, Ordering::SeqCst);
            CURSOR_DPI.store(dpi, Ordering::SeqCst);
            CURSOR_POS.store(true, Ordering::SeqCst);
        }
    }

    /// Çalışma alanı (sol, üst, sağ, alt): verilen dikdörtgene en yakın monitörün.
    fn work_area_near(rc: &RECT) -> Option<(i32, i32, i32, i32)> {
        unsafe {
            let mon = MonitorFromRect(rc, MONITOR_DEFAULTTONEAREST);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(mon, &mut mi) != 0 {
                let r = mi.rcWork;
                Some((r.left, r.top, r.right, r.bottom))
            } else {
                None
            }
        }
    }

    static DRAG_X0: AtomicI32 = AtomicI32::new(0);
    static DRAG_Y0: AtomicI32 = AtomicI32::new(0);

    /// (sol, üst, sağ, alt) fiziksel piksel
    fn window_rect(h: HWND) -> Option<(i32, i32, i32, i32)> {
        if h.is_null() {
            return None;
        }
        unsafe {
            let mut rc: RECT = std::mem::zeroed();
            (GetWindowRect(h, &mut rc) != 0).then_some((rc.left, rc.top, rc.right, rc.bottom))
        }
    }

    fn window_pos() -> Option<(i32, i32)> {
        let h = main_hwnd();
        if h.is_null() {
            return None;
        }
        unsafe {
            let mut rc: RECT = std::mem::zeroed();
            (GetWindowRect(h, &mut rc) != 0).then_some((rc.left, rc.top))
        }
    }

    /// Sürükleme başlıyor: başlangıç konumunu not al (yalnızca gerçekten taşınırsa kaydedilir).
    pub fn begin_drag() {
        if let Some((x, y)) = window_pos() {
            DRAG_X0.store(x, Ordering::SeqCst);
            DRAG_Y0.store(y, Ordering::SeqCst);
            DRAGGING.store(true, Ordering::SeqCst);
        }
    }

    /// Sürüklemeden sonra pencere başlangıç konumundan ayrıldıysa konumu kullanıcı konumu yap.
    /// Her karede çağrılır (ucuz); `hide()` de son kez çağırır.
    pub fn track_drag() {
        if !DRAGGING.load(Ordering::SeqCst) {
            return;
        }
        if let Some((x, y)) = window_pos()
            && (x != DRAG_X0.load(Ordering::SeqCst) || y != DRAG_Y0.load(Ordering::SeqCst))
        {
            USER_X.store(x, Ordering::SeqCst);
            USER_Y.store(y, Ordering::SeqCst);
            USER_POS.store(true, Ordering::SeqCst);
        }
    }

    pub fn stop_drag_tracking() {
        track_drag();
        DRAGGING.store(false, Ordering::SeqCst);
    }

    /// Konumla: kilitli ve sürüklenmişse kullanıcının bıraktığı yer; değilse kilitsiz gösterimde
    /// hesaplanan "imleçte" sol-üst. `anchor_new_size`: boyut değişti (yeniden boyutlama); kilitliyken
    /// sürüklenmemiş pencere şu anki yerinde kalır (eski davranış: üst-orta çapa sabitti, sol-üst
    /// pencere büyüdükçe kayardı; artık sol-üst sabit). Başka iş parçacığından çağrıldığında
    /// SWP_ASYNCWINDOWPOS ile asla bloklanmaz.
    fn place(h: HWND, flags: u32, anchor_new_size: bool) {
        let locked = is_locked();
        let user = locked && USER_POS.load(Ordering::SeqCst);
        let (mut w, mut hh) = (W.load(Ordering::SeqCst), H.load(Ordering::SeqCst));
        let cur = window_rect(h);
        let visible = unsafe { IsWindowVisible(h) } != 0;

        let target: Option<(i32, i32)> = if user {
            // pencere görünürse (örn. boyut değişimi) şu anki konumu koru, gizliyse kaydedileni kullan
            Some(if visible { cur.map(|r| (r.0, r.1)).unwrap_or((USER_X.load(Ordering::SeqCst), USER_Y.load(Ordering::SeqCst))) } else { (USER_X.load(Ordering::SeqCst), USER_Y.load(Ordering::SeqCst)) })
        } else if anchor_new_size {
            // boyut değişimi: pencere bulunduğu yerde kalır (yalnızca ekran içine sıkıştırılır)
            cur.map(|r| (r.0, r.1))
        } else if locked {
            // kilitli gösterim, sürüklenmemiş: en son bulunduğu yer (kilitsizken imleçte açıldığı yer)
            cur.map(|r| (r.0, r.1))
        } else if CURSOR_POS.load(Ordering::SeqCst) {
            // Boyut pencerenin şu anki DPI'ına göre hesaplandı; hedef monitörün DPI'ı farklıysa ölçekle
            let wdpi = unsafe { GetDpiForWindow(h) } as i32;
            let mdpi = CURSOR_DPI.load(Ordering::SeqCst);
            if wdpi > 0 && mdpi > 0 && wdpi != mdpi {
                w = w * mdpi / wdpi;
                hh = hh * mdpi / wdpi;
            }
            Some((CURSOR_X.load(Ordering::SeqCst), CURSOR_Y.load(Ordering::SeqCst)))
        } else {
            None // hiç gösterilmedi: konumu değiştirme
        };
        let (x, y) = match target {
            Some((tx, ty)) => {
                // ekran dışında / ayrılmış monitörde / görev çubuğunun altında kalmasın
                let probe = RECT { left: tx, top: ty, right: tx + w.max(1), bottom: ty + hh.max(1) };
                match work_area_near(&probe) {
                    Some(work) if w > 0 && hh > 0 => clamp_to_work(tx, ty, w, hh, work),
                    _ => (tx, ty),
                }
            }
            None => (0, 0),
        };
        let no_move = if target.is_none() { SWP_NOMOVE } else { 0 };
        unsafe {
            let own = GetWindowThreadProcessId(h, std::ptr::null_mut()) == GetCurrentThreadId();
            let flags = if own { flags } else { flags | SWP_ASYNCWINDOWPOS };
            if w > 0 && hh > 0 {
                SetWindowPos(h, HWND_TOPMOST, x, y, w, hh, flags | no_move);
            } else {
                SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, flags | SWP_NOSIZE | SWP_NOMOVE);
            }
        }
    }

    fn foreground(h: HWND) {
        unsafe {
            if GetForegroundWindow() == h {
                return;
            }
            AllowSetForegroundWindow(ASFW_ANY);
            if SetForegroundWindow(h) != 0 && GetForegroundWindow() == h {
                return;
            }
            // Ön plan kilidi: ön plandaki iş parçacığının girişine geçici olarak bağlan.
            let fg = GetForegroundWindow();
            let ft = if fg.is_null() { 0 } else { GetWindowThreadProcessId(fg, std::ptr::null_mut()) };
            let me = GetCurrentThreadId();
            let target = GetWindowThreadProcessId(h, std::ptr::null_mut());
            let attached_fg = ft != 0 && ft != me && AttachThreadInput(me, ft, 1) != 0;
            let attached_tg = target != me && AttachThreadInput(me, target, 1) != 0;
            BringWindowToTop(h);
            SetForegroundWindow(h);
            SetFocus(h);
            if attached_tg {
                AttachThreadInput(me, target, 0);
            }
            if attached_fg {
                AttachThreadInput(me, ft, 0);
            }
            if GetForegroundWindow() != h {
                SwitchToThisWindow(h, 1);
            }
        }
    }

    pub fn show() {
        let h = main_hwnd();
        if h.is_null() {
            return;
        }
        // zaten görünür pencereyi (örn. tepsiden "Göster"; kilitsizken odaksız görünür pencereye F9)
        // sıfırlama/yeniden konumlama: yalnızca öne getir. İmlece yalnızca gizliyken açılışta gidilir.
        if is_visible() {
            WANT_VISIBLE.store(true, Ordering::SeqCst);
            // program görünür başladıysa (ilk kare) henüz hiç yerleşmedi: ilk kez imlece yerleştir
            if !is_locked() && !CURSOR_POS.load(Ordering::SeqCst) {
                compute_cursor_pos();
                place(h, SWP_SHOWWINDOW, false);
            }
            foreground(h);
            repaint();
            return;
        }
        WANT_VISIBLE.store(true, Ordering::SeqCst);
        LAST_SHOW_MS.store(now_ms(), Ordering::SeqCst);
        // kilitsiz: imlecin bulunduğu yerde aç. Kilitli: kullanıcının bıraktığı yer ya da
        // (sürüklenmediyse) en son gösterildiği yer.
        if !is_locked() {
            compute_cursor_pos();
        }
        place(h, SWP_SHOWWINDOW, false);
        unsafe {
            // eşzamansız: arayüz iş parçacığı meşgulse bile kısayol iş parçacığı bloklanmaz
            ShowWindowAsync(h, SW_SHOW);
            // ön plana almadan önce pencerenin gerçekten görünür olmasını kısa süre bekle
            for _ in 0..20 {
                if IsWindowVisible(h) != 0 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        foreground(h);
        SHOWN.store(true, Ordering::SeqCst);
        SHOW_AT.store(now_ms().max(1), Ordering::SeqCst);
        // ön plan kilidi ilk denemede reddederse 50 ms aralıkla birkaç kez daha dene
        FG_RETRIES.store(8, Ordering::SeqCst);
        let t = TRAY.load(Ordering::SeqCst);
        if t != 0 {
            unsafe {
                SetTimer(t as HWND, TIMER_FOREGROUND, 50, None);
            }
        }
        repaint();
    }

    pub fn hide() {
        // kilitliyken sürüklenmiş pencere gizlenmeden önce konumunu kaydet
        stop_drag_tracking();
        WANT_VISIBLE.store(false, Ordering::SeqCst);
        SHOW_AT.store(0, Ordering::SeqCst);
        FG_RETRIES.store(0, Ordering::SeqCst);
        HIDE_EPOCH.fetch_add(1, Ordering::SeqCst);
        let h = main_hwnd();
        if !h.is_null() {
            unsafe {
                ShowWindowAsync(h, SW_HIDE);
            }
        }
    }

    /// Gerçek durumdan karar ver (bkz. `toggle_decision`).
    pub fn toggle() {
        let h = main_hwnd();
        if h.is_null() {
            return;
        }
        match toggle_decision(is_visible(), unsafe { GetForegroundWindow() } == h, is_locked()) {
            ToggleAct::Hide => hide(),
            ToggleAct::Show => show(),
        }
    }

    /// Arayüzün "odak kaybı" gizlemesi: yalnızca gerçekten odak kaybedildiyse
    /// (ön planda başka pencere var) ve son göstermeden 500 ms geçtiyse.
    pub fn hide_if_unfocused() {
        let h = main_hwnd();
        if h.is_null() || !WANT_VISIBLE.load(Ordering::SeqCst) {
            return;
        }
        if now_ms().saturating_sub(LAST_SHOW_MS.load(Ordering::SeqCst)) < 500 {
            return;
        }
        let fg = unsafe { GetForegroundWindow() };
        if fg == h {
            return;
        }
        // tepsi menüsü gibi kendi pencerelerimiz ön plandaysa gizleme
        if !fg.is_null() {
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(fg, &mut pid) };
            if pid == unsafe { GetCurrentProcessId() } {
                return;
            }
        }
        hide();
    }

    fn foreground_retry(t: HWND) {
        let h = main_hwnd();
        let left = FG_RETRIES.fetch_sub(1, Ordering::SeqCst);
        if left <= 0 || h.is_null() || !WANT_VISIBLE.load(Ordering::SeqCst) || unsafe { GetForegroundWindow() } == h {
            FG_RETRIES.store(0, Ordering::SeqCst);
            unsafe { KillTimer(t, TIMER_FOREGROUND) };
            return;
        }
        if unsafe { IsWindowVisible(h) } == 0 {
            unsafe { ShowWindowAsync(h, SW_SHOW) };
        }
        foreground(h);
    }

    /// Pencere boyutunu (fiziksel piksel) ayarla; üst-orta çapa sabit kalır.
    pub fn resize(w: i32, h: i32) {
        if W.swap(w, Ordering::SeqCst) == w && H.swap(h, Ordering::SeqCst) == h {
            return;
        }
        let hw = main_hwnd();
        if !hw.is_null() {
            place(hw, SWP_NOACTIVATE, true);
        }
    }

    fn make_icon() -> HICON {
        // 32x32 BGRA: koyu yuvarlak kare + açık mavi büyüteç
        const S: i32 = 32;
        let mut px = vec![0u8; (S * S * 4) as usize];
        for y in 0..S {
            for x in 0..S {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                // yuvarlak kare maskesi
                let r = 7.0f32;
                let cx = fx.clamp(r, S as f32 - r);
                let cy = fy.clamp(r, S as f32 - r);
                let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                let a = (r + 0.5 - d).clamp(0.0, 1.0);
                let mut c = [0x2a as f32, 0x22 as f32, 0x1c as f32]; // BGR koyu
                // büyüteç halkası
                let dr = ((fx - 13.5).powi(2) + (fy - 13.5).powi(2)).sqrt();
                let ring = (2.2 - (dr - 7.0).abs()).clamp(0.0, 1.0);
                // sap
                let t = ((fx - 18.5) + (fy - 18.5)) / 2.0;
                let along = t.clamp(0.0, 7.0);
                let (qx, qy) = (18.5 + along, 18.5 + along);
                let dh = ((fx - qx).powi(2) + (fy - qy).powi(2)).sqrt();
                let handle = (2.4 - dh).clamp(0.0, 1.0);
                let m = ring.max(handle);
                let acc = [0xe0 as f32, 0xb0 as f32, 0x7e as f32];
                for k in 0..3 {
                    c[k] = c[k] * (1.0 - m) + acc[k] * m;
                }
                let i = ((y * S + x) * 4) as usize;
                px[i] = (c[0] * a) as u8;
                px[i + 1] = (c[1] * a) as u8;
                px[i + 2] = (c[2] * a) as u8;
                px[i + 3] = (a * 255.0) as u8;
            }
        }
        let and = vec![0u8; (S * S / 8) as usize];
        unsafe { CreateIcon(GetModuleHandleW(std::ptr::null()), S, S, 1, 32, and.as_ptr(), px.as_ptr()) }
    }

    /// Tepsi simgesi eklendi mi (Windows açılışında görev çubuğu henüz hazır olmayabilir: yeniden denenir).
    static TRAY_OK: AtomicBool = AtomicBool::new(false);
    /// Kısayol kaydı geçici olarak bırakıldı mı (ayarlarda kayıt sırasında).
    static HK_SUSPENDED: AtomicBool = AtomicBool::new(false);
    /// Açılışta başarısız kısayol/tepsi için yeniden deneme sayacı.
    static RETRY_TICKS: AtomicU32 = AtomicU32::new(0);

    fn add_tray(hwnd: HWND) -> bool {
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY;
            nid.hIcon = make_icon();
            let tip = wide(&format!("Fastplorer · {}", hotkey_label()));
            for (i, c) in tip.iter().take(nid.szTip.len() - 1).enumerate() {
                nid.szTip[i] = *c;
            }
            let ok = Shell_NotifyIconW(NIM_ADD, &nid) != 0;
            TRAY_OK.store(ok, Ordering::SeqCst);
            ok
        }
    }

    /// Çıkmadan önce tepsi simgesini kaldır (hayalet simge kalmasın).
    pub fn remove_tray_now() {
        let t = TRAY.load(Ordering::SeqCst);
        if t != 0 {
            remove_tray(t as HWND);
        }
    }

    fn remove_tray(hwnd: HWND) {
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }

    fn hotkey_label() -> String {
        crate::config::Hotkey { mods: HK_MODS.load(Ordering::SeqCst), vk: HK_VK.load(Ordering::SeqCst) }.label()
    }

    fn tray_menu(hwnd: HWND) {
        unsafe {
            let m = CreatePopupMenu();
            let a = wide(&tf!("Göster\t{}", "Show\t{}", hotkey_label()));
            let s = wide(t!("Ayarlar", "Settings"));
            let b = wide(t!("Çıkış", "Exit"));
            AppendMenuW(m, MF_STRING, 1, a.as_ptr());
            AppendMenuW(m, MF_STRING, 3, s.as_ptr());
            AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(m, MF_STRING, 2, b.as_ptr());
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, std::ptr::null());
            DestroyMenu(m);
            PostMessageW(hwnd, WM_NULL, 0, 0);
            match cmd {
                1 => show(),
                3 => {
                    OPEN_SETTINGS.store(true, Ordering::SeqCst);
                    show();
                }
                2 => {
                    remove_tray(hwnd);
                    std::process::exit(0);
                }
                _ => {}
            }
        }
    }

    fn register(hwnd: HWND, mods: u32, vk: u32) -> bool {
        unsafe { RegisterHotKey(hwnd, HOTKEY_ID, mods | MOD_NOREPEAT, vk) != 0 }
    }

    unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe {
            match msg {
                WM_HOTKEY => {
                    // çift/tekrarlı WM_HOTKEY'e karşı 250 ms sıçrama önleme (MOD_NOREPEAT ile birlikte)
                    let now = now_ms();
                    if now.saturating_sub(LAST_HOTKEY_MS.load(Ordering::SeqCst)) >= 250 {
                        LAST_HOTKEY_MS.store(now, Ordering::SeqCst);
                        toggle();
                    }
                    0
                }
                WM_TIMER if wp == TIMER_FOREGROUND => {
                    foreground_retry(h);
                    0
                }
                WM_QUIT_REQ => {
                    crate::startup::log("kurulum: çıkış isteği alındı, çıkılıyor");
                    remove_tray(h);
                    std::process::exit(0);
                }
                WM_SHOW_REQ => {
                    show();
                    0
                }
                WM_COPYDATA => {
                    let cds = lp as *const CopyData;
                    if cds.is_null() || (*cds).dw_data != COPY_OPEN || (*cds).lp_data.is_null() || (*cds).cb_data > 64 * 1024 {
                        return 0;
                    }
                    let n = (*cds).cb_data as usize / 2;
                    let p = String::from_utf16_lossy(std::slice::from_raw_parts((*cds).lp_data as *const u16, n));
                    // önce göster (arayüzü sıfırlar), sonra yolu aç
                    show();
                    if let Some(p) = crate::startup::clean_open_path(&p) {
                        super::request_open(p);
                    }
                    1
                }
                WM_SET_HOTKEY => {
                    // yeni kısayolu dene; olmazsa eskisine dön
                    let (mods, vk) = (wp as u32, lp as u32);
                    UnregisterHotKey(h, HOTKEY_ID);
                    if register(h, mods, vk) {
                        HK_MODS.store(mods, Ordering::SeqCst);
                        HK_VK.store(vk, Ordering::SeqCst);
                        HOTKEY_OK.store(true, Ordering::SeqCst);
                        HK_RESULT.store(1, Ordering::SeqCst);
                    } else {
                        let ok = register(h, HK_MODS.load(Ordering::SeqCst), HK_VK.load(Ordering::SeqCst));
                        HOTKEY_OK.store(ok, Ordering::SeqCst);
                        HK_RESULT.store(2, Ordering::SeqCst);
                    }
                    remove_tray(h);
                    add_tray(h);
                    repaint();
                    0
                }
                WM_SUSPEND_HOTKEY => {
                    HK_SUSPENDED.store(wp != 0, Ordering::SeqCst);
                    if wp != 0 {
                        UnregisterHotKey(h, HOTKEY_ID);
                    } else {
                        UnregisterHotKey(h, HOTKEY_ID);
                        let ok = register(h, HK_MODS.load(Ordering::SeqCst), HK_VK.load(Ordering::SeqCst));
                        HOTKEY_OK.store(ok, Ordering::SeqCst);
                    }
                    0
                }
                WM_TIMER if wp == TIMER_WATCHDOG => {
                    watchdog();
                    0
                }
                WM_TRAY => {
                    match (lp as u32) & 0xffff {
                        WM_LBUTTONUP => toggle(),
                        WM_RBUTTONUP | WM_CONTEXTMENU => tray_menu(h),
                        _ => {}
                    }
                    0
                }
                m if m != 0 && m as i32 == TASKBAR_CREATED.load(Ordering::SeqCst) => {
                    add_tray(h);
                    0
                }
                WM_TIMER if wp == TIMER_RETRY => {
                    startup_retry(h);
                    0
                }
                _ => DefWindowProcW(h, msg, wp, lp),
            }
        }
    }

    /// Bekçi: "göster" istendi ama arayüz kare çizmediyse pencereyi yeniden göster,
    /// geçersiz kıl ve egui döngüsünü uyandır. Kısayol iş parçacığı arayüzden bağımsızdır.
    fn watchdog() {
        let at = SHOW_AT.load(Ordering::SeqCst);
        if at == 0 || !WANT_VISIBLE.load(Ordering::SeqCst) {
            return;
        }
        let now = now_ms();
        if now.saturating_sub(at) < 600 || HEARTBEAT.load(Ordering::Relaxed) >= at {
            return;
        }
        let h = main_hwnd();
        if h.is_null() {
            return;
        }
        unsafe {
            if IsWindowVisible(h) == 0 {
                ShowWindowAsync(h, SW_SHOW);
            }
            InvalidateRect(h, std::ptr::null(), 0);
            PostMessageW(h, WM_NULL, 0, 0);
        }
        repaint();
        foreground(h);
        if now.saturating_sub(at) > 10_000 {
            SHOW_AT.store(0, Ordering::SeqCst); // vazgeç
        }
    }

    /// Windows açılışında kısayol (başka bir uygulama henüz bırakmamış olabilir) ya da tepsi
    /// (görev çubuğu henüz hazır değil) başarısız olduysa 2 sn aralıkla ~5 dk yeniden dene.
    fn startup_retry(h: HWND) {
        let n = RETRY_TICKS.fetch_add(1, Ordering::SeqCst);
        let mut pending = false;
        if !HOTKEY_OK.load(Ordering::SeqCst) && !HK_SUSPENDED.load(Ordering::SeqCst) {
            unsafe { UnregisterHotKey(h, HOTKEY_ID) };
            let ok = register(h, HK_MODS.load(Ordering::SeqCst), HK_VK.load(Ordering::SeqCst));
            HOTKEY_OK.store(ok, Ordering::SeqCst);
            if ok {
                crate::startup::log(format!("kısayol {} kaydedildi ({}. denemede)", hotkey_label(), n + 2));
                repaint();
            }
            pending |= !ok;
        }
        if !TRAY_OK.load(Ordering::SeqCst) {
            let ok = add_tray(h);
            if ok {
                crate::startup::log(format!("tepsi simgesi eklendi ({}. denemede)", n + 2));
            }
            pending |= !ok;
        }
        if !pending || n >= 150 {
            if pending {
                crate::startup::log("kısayol/tepsi denemeleri bırakıldı (5 dk)");
            }
            unsafe { KillTimer(h, TIMER_RETRY) };
        }
    }

    /// Kısayol + tepsi iş parçacığı (egui döngüsünden bağımsız ileti döngüsü).
    pub fn start() {
        std::thread::spawn(|| unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let cls = wide(TRAY_CLASS);
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(wndproc);
            wc.hInstance = hinst;
            wc.lpszClassName = cls.as_ptr();
            RegisterClassW(&wc);
            let title = wide("Fastplorer tepsi");
            // Görünmez üst düzey pencere: tepsi bildirimleri ve TaskbarCreated yayını için
            // (HWND_MESSAGE pencereleri yayın iletilerini almaz). Kısayol da buna kaydedilir.
            // Windows açılışında pencere oluşturma geçici olarak başarısız olabilir: birkaç kez dene
            let mut hwnd: HWND = std::ptr::null_mut();
            for k in 0..10 {
                hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, cls.as_ptr(), title.as_ptr(), WS_POPUP, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), hinst, std::ptr::null());
                if !hwnd.is_null() {
                    break;
                }
                crate::startup::log(format!("tepsi penceresi oluşturulamadı (deneme {}), hata {}", k + 1, GetLastError()));
                std::thread::sleep(std::time::Duration::from_millis(1000));
            }
            if hwnd.is_null() {
                HOTKEY_OK.store(false, Ordering::SeqCst);
                return;
            }
            TRAY.store(hwnd as isize, Ordering::SeqCst);
            let tc = wide("TaskbarCreated");
            TASKBAR_CREATED.store(RegisterWindowMessageW(tc.as_ptr()) as i32, Ordering::SeqCst);
            let ok = register(hwnd, HK_MODS.load(Ordering::SeqCst), HK_VK.load(Ordering::SeqCst));
            HOTKEY_OK.store(ok, Ordering::SeqCst);
            let tray = add_tray(hwnd);
            crate::startup::log(format!("kısayol {}: {} · tepsi: {}", hotkey_label(), if ok { "tamam" } else { "kaydedilemedi, yeniden denenecek" }, if tray { "tamam" } else { "eklenemedi, yeniden denenecek" }));
            if !ok || !tray {
                SetTimer(hwnd, TIMER_RETRY, 2000, None);
            }
            SetTimer(hwnd, TIMER_WATCHDOG, 400, None);
            repaint();
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }

    pub fn post(msg: u32, wp: usize, lp: isize) -> bool {
        let t = TRAY.load(Ordering::SeqCst);
        t != 0 && unsafe { PostMessageW(t as HWND, msg, wp, lp) } != 0
    }

    pub fn set_hotkey(mods: u32, vk: u32) -> bool {
        HK_RESULT.store(0, Ordering::SeqCst);
        post(WM_SET_HOTKEY, mods as usize, vk as isize)
    }

    pub fn suspend_hotkey(on: bool) {
        post(WM_SUSPEND_HOTKEY, on as usize, 0);
    }

    // ---- Oturum açılışında başlat (HKCU Run) ----
    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const APPROVED_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

    /// Run değeri: tırnak içinde tam exe yolu + --hidden.
    pub fn run_value() -> Option<String> {
        let exe = crate::install::registry_exe_path()?;
        Some(super::autostart_command(&exe))
    }

    fn read_value(key: &str, name: &str) -> Option<Vec<u8>> {
        use windows_sys::Win32::System::Registry::*;
        unsafe {
            let (k, n) = (wide(key), wide(name));
            let mut size: u32 = 0;
            if RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), RRF_RT_ANY, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) != 0 || size == 0 {
                return None;
            }
            let mut buf = vec![0u8; size as usize];
            if RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), RRF_RT_ANY, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut size) != 0 {
                return None;
            }
            buf.truncate(size as usize);
            Some(buf)
        }
    }

    fn utf16_bytes_to_string(b: &[u8]) -> String {
        let w: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&c| c != 0).collect();
        String::from_utf16_lossy(&w)
    }

    /// `explicit`: kullanıcı ayarlardan açtı (Görev Yöneticisi'ndeki "devre dışı" işareti de kaldırılır).
    pub fn set_autostart(on: bool, explicit: bool) -> bool {
        use windows_sys::Win32::System::Registry::*;
        unsafe {
            let key = wide(RUN_KEY);
            let name = wide("Fastplorer");
            let mut hk: HKEY = std::ptr::null_mut();
            if RegCreateKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE | KEY_QUERY_VALUE, std::ptr::null(), &mut hk, std::ptr::null_mut()) != 0 {
                crate::startup::log("başlangıç kaydı açılamadı (HKCU Run)");
                return false;
            }
            // eski ad ("bul") kaydını her durumda kaldır
            let old = wide("bul");
            RegDeleteValueW(hk, old.as_ptr());
            if on {
                let Some(val) = run_value() else {
                    RegCloseKey(hk);
                    return false;
                };
                let v = wide(&val);
                let ok = RegSetValueExW(hk, name.as_ptr(), 0, REG_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32) == 0;
                RegCloseKey(hk);
                // geri oku ve doğrula
                let back = read_value(RUN_KEY, "Fastplorer").map(|b| utf16_bytes_to_string(&b));
                let verified = back.as_deref() == Some(val.as_str());
                if explicit {
                    clear_startup_disabled();
                }
                let disabled = startup_disabled();
                crate::startup::log(format!(
                    "başlangıç kaydı: {} · doğrulama: {}{}",
                    val,
                    if verified { "tamam" } else { "UYUŞMUYOR" },
                    if disabled { " · DİKKAT: Görev Yöneticisi > Başlangıç uygulamaları'nda devre dışı" } else { "" }
                ));
                ok && verified
            } else {
                let e = RegDeleteValueW(hk, name.as_ptr());
                RegCloseKey(hk);
                crate::startup::log("başlangıç kaydı kaldırıldı");
                e == 0 || e == ERROR_FILE_NOT_FOUND
            }
        }
    }

    /// Explorer sağ tık menüsü: HKCU\\Software\\Classes altındaki "Fastplorer" anahtarlarını yaz ya da sil.
    pub fn set_explorer_menu(on: bool) -> bool {
        use windows_sys::Win32::System::Registry::*;
        let exe = match crate::install::registry_exe_path() {
            Some(e) => e,
            None => return false,
        };
        let set_sz = |key: &str, name: Option<&str>, val: &str| -> bool {
            unsafe {
                let k = wide(key);
                let mut hk: HKEY = std::ptr::null_mut();
                if RegCreateKeyExW(HKEY_CURRENT_USER, k.as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(), &mut hk, std::ptr::null_mut()) != 0 {
                    return false;
                }
                let n = name.map(wide);
                let v = wide(val);
                let ok = RegSetValueExW(hk, n.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()), 0, REG_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32) == 0;
                RegCloseKey(hk);
                ok
            }
        };
        let mut ok = true;
        for e in super::explorer_menu_entries(&exe) {
            if on {
                ok &= set_sz(&e.key, None, &e.label);
                ok &= set_sz(&e.key, Some("Icon"), &e.icon);
                ok &= set_sz(&format!("{}\\command", e.key), None, &e.command);
            } else {
                let k = wide(&e.key);
                let r = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, k.as_ptr()) };
                ok &= r == 0 || r == ERROR_FILE_NOT_FOUND;
            }
        }
        crate::startup::log(if on { "Explorer sağ tık menüsü eklendi" } else { "Explorer sağ tık menüsü kaldırıldı" });
        ok
    }

    fn reg_read_sz(key: &str, name: Option<&str>) -> Option<String> {
        use windows_sys::Win32::System::Registry::*;
        unsafe {
            let (k, n) = (wide(key), name.map(wide));
            let np = n.as_ref().map_or(std::ptr::null(), |n| n.as_ptr());
            let mut size: u32 = 0;
            if RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), np, RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) != 0 || size == 0 {
                return None;
            }
            let mut buf = vec![0u8; size as usize];
            if RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), np, RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut size) != 0 {
                return None;
            }
            buf.truncate(size as usize);
            Some(utf16_bytes_to_string(&buf))
        }
    }

    pub struct WinMenuRegistry;

    impl super::MenuRegistry for WinMenuRegistry {
        fn read(&self) -> Vec<super::RegisteredMenu> {
            super::MENU_TARGETS
                .iter()
                .map(|(cls, _)| {
                    let key = format!("Software\\Classes\\{cls}\\shell\\Fastplorer");
                    super::RegisteredMenu {
                        command: reg_read_sz(&format!("{key}\\command"), None),
                        icon: reg_read_sz(&key, Some("Icon")),
                    }
                })
                .collect()
        }
        fn write_all(&self, _exe: &str) -> bool {
            // bugünkü yazma yolu (etiket, Icon, command) aynen kullanılır
            set_explorer_menu(true)
        }
    }

    /// Görev Yöneticisi > Başlangıç uygulamaları'nda devre dışı mı? (StartupApproved ilk bayt tek sayı = kapalı)
    pub fn startup_disabled() -> bool {
        read_value(APPROVED_KEY, "Fastplorer").and_then(|b| b.first().copied()).is_some_and(|b| b & 1 == 1)
    }

    fn clear_startup_disabled() {
        use windows_sys::Win32::System::Registry::*;
        if !startup_disabled() {
            return;
        }
        unsafe {
            let key = wide(APPROVED_KEY);
            let name = wide("Fastplorer");
            let mut hk: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, KEY_SET_VALUE, &mut hk) == 0 {
                RegDeleteValueW(hk, name.as_ptr());
                RegCloseKey(hk);
                crate::startup::log("Görev Yöneticisi'ndeki \"devre dışı\" işareti kaldırıldı (kullanıcı ayarlardan açtı)");
            }
        }
    }

    // ---- Geri Dönüşüm Kutusu ----
    /// Yalnızca Geri Dönüşüm Kutusu'na gönderir; kalıcı silme gerektiren sürücülerde reddeder.
    pub fn recycle(paths: &[String]) -> Result<(), String> {
        use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
        for p in paths {
            let root: String = {
                let pb = std::path::Path::new(p);
                match pb.components().next() {
                    Some(std::path::Component::Prefix(pr)) => format!("{}\\", pr.as_os_str().to_string_lossy()),
                    _ => return Err(tf!("Desteklenmeyen yol: {p}", "Unsupported path: {p}")),
                }
            };
            let w = wide(&root);
            // 3 = DRIVE_FIXED: Geri Dönüşüm Kutusu olan tek güvenli tür
            if unsafe { GetDriveTypeW(w.as_ptr()) } != 3 {
                return Err(t!("Bu sürücüde Geri Dönüşüm Kutusu yok; güvenlik için silinmedi", "This drive has no Recycle Bin; not deleted for safety").into());
            }
        }
        // çift sıfır sonlu liste
        let mut from: Vec<u16> = Vec::new();
        for p in paths {
            from.extend(p.encode_utf16());
            from.push(0);
        }
        from.push(0);
        unsafe {
            let mut op: SHFILEOPSTRUCTW = std::mem::zeroed();
            op.wFunc = FO_DELETE;
            op.pFrom = from.as_ptr();
            // FOF_ALLOWUNDO: Geri Dönüşüm Kutusu. FOF_WANTNUKEWARNING: kalıcı silinecekse uyar (onaysız kalıcı silme yok).
            op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_WANTNUKEWARNING) as u16;
            let r = SHFileOperationW(&mut op);
            if r != 0 {
                return Err(tf!("Geri Dönüşüm Kutusu'na gönderilemedi (kod {r})", "Could not move to the Recycle Bin (code {r})"));
            }
            if op.fAnyOperationsAborted != 0 {
                return Err(t!("İşlem iptal edildi", "Operation cancelled").into());
            }
        }
        Ok(())
    }
}

/// Windows açılışı için Run kaydı değeri: boşluklu yollar için tırnaklı tam exe yolu + --hidden.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn autostart_command(exe: &str) -> String {
    format!("\"{}\" --hidden", exe.trim_matches('"'))
}

/// Kısayol + tepsi iş parçacığını başlat (bir kez). Arayüzden bağımsızdır: `--hidden` ile
/// açılışta pencere hiç çizilmese de F9 ve tepsi simgesi çalışır.
pub fn start_background(hotkey: crate::config::Hotkey) {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    HK_MODS.store(hotkey.mods, Ordering::SeqCst);
    HK_VK.store(hotkey.vk, Ordering::SeqCst);
    #[cfg(windows)]
    win::start();
}

/// egui bağlamını kaydet (arka plan iş parçacıklarından yeniden çizim isteği için).
pub fn set_ctx(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
}

/// İlk karede çağrılır (arka plan zaten başladıysa yalnızca bağlamı kaydeder).
pub fn init(ctx: &egui::Context, hotkey: crate::config::Hotkey) {
    set_ctx(ctx);
    start_background(hotkey);
}

/// Çıkmadan önce (ör. yeniden başlatma) tepsi simgesini kaldır.
pub fn shutdown() {
    #[cfg(windows)]
    win::remove_tray_now();
}

/// `signal`: zaten çalışan örneğe "göster" denilsin mi (--hidden ile açılışta hayır).
/// `wait`: yeniden başlatma denemesi; önceki örneğin kapanması beklenir.
/// `open`: çalışan örneğe iletilecek yol (Explorer sağ tık menüsü, "--open").
pub fn single_instance(signal: bool, wait: bool, open: Option<&str>) -> bool {
    #[cfg(windows)]
    {
        win::single_instance(signal, wait, open)
    }
    #[cfg(not(windows))]
    {
        let _ = (signal, wait, open);
        true
    }
}

/// Explorer sağ tık menüsü kaydı (HKCU\\Software\\Classes altında).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    /// HKCU'ya göre anahtar yolu (ör. Software\\Classes\\Directory\\shell\\Fastplorer).
    pub key: String,
    pub label: String,
    pub icon: String,
    /// "command" alt anahtarının varsayılan değeri.
    pub command: String,
}

/// Menünün ekleneceği yerler ve yol yer tutucusu: klasör, klasör arka planı, sürücü ("%V"),
/// dosya ("%1"; Fastplorer dosyanın klasörünü açar, dosyayı seçer).
pub const MENU_TARGETS: [(&str, &str); 4] = [("Directory", "%V"), ("Directory\\Background", "%V"), ("Drive", "%V"), ("*", "%1")];

/// Sağ tık menüsünün komut satırı: tırnaklı exe + --open + tırnaklı yol.
pub fn explorer_menu_command(exe: &str, placeholder: &str) -> String {
    format!("\"{}\" --open \"{}\"", exe.trim_matches('"'), placeholder)
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn explorer_menu_entries(exe: &str) -> Vec<MenuEntry> {
    let exe = exe.trim_matches('"');
    MENU_TARGETS
        .iter()
        .map(|(cls, ph)| MenuEntry {
            key: format!("Software\\Classes\\{cls}\\shell\\Fastplorer"),
            label: t!("Fastplorer ile aç", "Open in Fastplorer").to_string(),
            icon: format!("{exe},0"),
            command: explorer_menu_command(exe, ph),
        })
        .collect()
}

/// Kayıtlı bir menü girdisinin okunan değerleri.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct RegisteredMenu {
    pub command: Option<String>,
    pub icon: Option<String>,
}

/// Kayıt defteri erişimi (testlerde bellekteki sahte kayıt defteri).
#[cfg_attr(not(windows), allow(dead_code))]
pub trait MenuRegistry {
    /// 4 hedefin (klasör, arka plan, sürücü, dosya) komut ve simge değerleri; sıra `MENU_TARGETS`.
    fn read(&self) -> Vec<RegisteredMenu>;
    /// Tüm girdileri bu exe için yaz (bugünkü biçim).
    fn write_all(&self, exe: &str) -> bool;
}

/// Yol karşılaştırma anahtarı: `\\?\` öneki atılır, `/` → `\`, sondaki `\` atılır, küçük harf
/// (Windows yolları büyük/küçük harfe duyarsız).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn norm_path(p: &str) -> String {
    let p = p.trim().trim_matches('"');
    let p = p.strip_prefix(r"\\?\").unwrap_or(p);
    let p = p.replace('/', "\\");
    p.trim_end_matches('\\').to_lowercase()
}

/// `"C:\a\b.exe" --open "%V"` → `C:\a\b.exe`; `C:\a\b.exe,0` → `C:\a\b.exe`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn exe_from_command(cmd: &str) -> Option<String> {
    let c = cmd.trim();
    if let Some(rest) = c.strip_prefix('"') {
        let end = rest.find('"')?;
        Some(rest[..end].to_string())
    } else {
        c.split_whitespace().next().map(|s| s.to_string())
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn exe_from_icon(icon: &str) -> Option<String> {
    let i = icon.trim().trim_matches('"');
    let i = match i.rfind(',') {
        Some(k) if i[k + 1..].trim().parse::<i32>().is_ok() => &i[..k],
        _ => i,
    };
    (!i.is_empty()).then(|| i.trim_matches('"').to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum HealDecision {
    /// Ayar kapalı: hiçbir şey yapılmaz.
    SettingOff,
    /// Kayıtlar güncel: yazma yok.
    UpToDate,
    /// En az bir girdi eksik (anahtar silinmiş).
    KeysMissing,
    /// Kayıtlı exe yolu şu anki exe'den farklı.
    PathDiffers,
    /// Kayıtlı exe diskte yok.
    ExeMissing,
}

impl HealDecision {
    pub fn needs_write(self) -> bool {
        matches!(self, HealDecision::KeysMissing | HealDecision::PathDiffers | HealDecision::ExeMissing)
    }
}

/// Karar: ayar açıksa kayıtlı komut/simge yolları şu anki exe ile karşılaştırılır.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn heal_decision(setting_on: bool, current_exe: &str, registered: &[RegisteredMenu], exists: &dyn Fn(&str) -> bool) -> HealDecision {
    if !setting_on {
        return HealDecision::SettingOff;
    }
    let cur = norm_path(current_exe);
    let expected = MENU_TARGETS.len();
    let mut missing = registered.len() < expected;
    let mut differs = false;
    let mut gone = false;
    for i in 0..expected {
        let Some(r) = registered.get(i) else { break };
        match (&r.command, &r.icon) {
            (Some(cmd), Some(icon)) => {
                let cexe = exe_from_command(cmd);
                let iexe = exe_from_icon(icon);
                for p in [&cexe, &iexe] {
                    match p {
                        Some(p) if norm_path(p) == cur => {}
                        Some(p) => {
                            differs = true;
                            if !exists(p) {
                                gone = true;
                            }
                        }
                        None => missing = true,
                    }
                }
            }
            _ => missing = true,
        }
    }
    if gone {
        HealDecision::ExeMissing
    } else if missing {
        HealDecision::KeysMissing
    } else if differs {
        HealDecision::PathDiffers
    } else {
        HealDecision::UpToDate
    }
}

/// Kendi kendini onarma: gerekiyorsa tüm girdileri şu anki exe'ye yazar. Yazıldıysa `true`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn heal_explorer_menu(setting_on: bool, current_exe: &str, reg: &dyn MenuRegistry, exists: &dyn Fn(&str) -> bool) -> (HealDecision, bool) {
    let d = heal_decision(setting_on, current_exe, &reg.read(), exists);
    let wrote = d.needs_write() && reg.write_all(current_exe);
    (d, wrote)
}

/// Şu anki exe'nin yolu (kanonik, `\\?\` öneki olmadan).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn current_exe_path() -> Option<String> {
    let p = std::env::current_exe().ok()?;
    let p = std::fs::canonicalize(&p).unwrap_or(p);
    let s = p.to_string_lossy().to_string();
    Some(s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s))
}

/// Explorer sağ tık menüsünü ekle/kaldır (yalnızca bu kullanıcı; yönetici gerekmez).
pub fn set_explorer_menu(on: bool) -> bool {
    #[cfg(windows)]
    {
        win::set_explorer_menu(on)
    }
    #[cfg(not(windows))]
    {
        let _ = on;
        true
    }
}

/// Açılışta arka planda: ayar açıksa Explorer sağ tık menüsü kayıtlarını şu anki exe'ye göre
/// denetle ve gerekirse (yol değişmiş, exe yok, anahtar silinmiş) yeniden yaz. Sonuç
/// `take_menu_healed` ile okunur.
pub fn heal_explorer_menu_background(setting_on: bool) {
    if !setting_on {
        return;
    }
    std::thread::spawn(move || {
        #[cfg(windows)]
        {
            let Some(exe) = crate::install::registry_exe_path() else { return };
            let exists = |p: &str| std::path::Path::new(p).is_file();
            let (d, wrote) = heal_explorer_menu(true, &exe, &win::WinMenuRegistry, &exists);
            if wrote {
                crate::startup::log(format!("Explorer sağ tık menüsü bu exe'ye güncellendi ({d:?}): {exe}"));
                MENU_HEALED.store(true, Ordering::SeqCst);
                repaint();
            }
        }
    });
}

static MENU_HEALED: AtomicBool = AtomicBool::new(false);

pub fn take_menu_healed() -> bool {
    MENU_HEALED.swap(false, Ordering::SeqCst)
}

pub fn hide(ctx: &egui::Context) {
    #[cfg(windows)]
    {
        let _ = ctx;
        win::hide();
    }
    #[cfg(not(windows))]
    {
        // Linux'ta (yalnızca deneme): BUL_NOHIDE ile gizlemeyi kapat
        if std::env::var_os("BUL_NOHIDE").is_none() {
            HIDE_EPOCH.fetch_add(1, Ordering::SeqCst);
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Minimized(true));
        }
    }
}

/// Kilitliyken simgeden tutup pencereyi taşı (yerel sürükleme: Windows'ta WM_NCLBUTTONDOWN/HTCAPTION).
pub fn start_drag(ctx: &egui::Context) {
    #[cfg(windows)]
    win::begin_drag();
    ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::StartDrag);
}

/// Her karede: sürüklenen pencerenin konumunu hatırla (Windows). Kilit açılınca izleme biter.
pub fn sync_drag(locked: bool) {
    #[cfg(windows)]
    {
        if locked {
            win::track_drag();
        } else {
            win::stop_drag_tracking();
        }
    }
    #[cfg(not(windows))]
    let _ = locked;
}

/// Odak kaybında gizle (Windows'ta gerçek ön plan durumu doğrulanır).
pub fn hide_if_unfocused(ctx: &egui::Context) {
    #[cfg(windows)]
    {
        let _ = ctx;
        win::hide_if_unfocused();
    }
    #[cfg(not(windows))]
    hide(ctx);
}

pub fn show() {
    #[cfg(windows)]
    win::show();
    #[cfg(not(windows))]
    {
        SHOWN.store(true, Ordering::SeqCst);
        repaint();
    }
}

/// Pencere boyutu (nokta cinsinden) değiştiğinde. Pencere tam olarak kutu boyutundadır.
pub fn resize(ctx: &egui::Context, size: egui::Vec2) {
    #[cfg(windows)]
    {
        let ppp = ctx.pixels_per_point();
        win::resize((size.x * ppp).round() as i32, (size.y * ppp).round() as i32);
    }
    #[cfg(not(windows))]
    ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::InnerSize(size));
}

/// Yeni genel kısayolu kaydetmeyi dene (sonuç `hotkey_result` ile okunur).
pub fn set_hotkey(h: crate::config::Hotkey) {
    #[cfg(windows)]
    {
        if !win::set_hotkey(h.mods, h.vk) {
            HK_RESULT.store(2, Ordering::SeqCst);
        }
    }
    #[cfg(not(windows))]
    {
        HK_MODS.store(h.mods, Ordering::SeqCst);
        HK_VK.store(h.vk, Ordering::SeqCst);
        HK_RESULT.store(1, Ordering::SeqCst);
    }
}

/// None = bekliyor, Some(true) = kaydedildi, Some(false) = kullanılamıyor.
pub fn hotkey_result() -> Option<bool> {
    match HK_RESULT.load(Ordering::SeqCst) {
        0 => None,
        1 => Some(true),
        _ => Some(false),
    }
}

/// Kısayol kaydedilirken genel kısayolu geçici olarak bırak (aynı tuşa basılabilsin).
pub fn suspend_hotkey(on: bool) {
    #[cfg(windows)]
    win::suspend_hotkey(on);
    #[cfg(not(windows))]
    let _ = on;
}

/// `explicit`: kullanıcı ayarlardan değiştirdi (her açılıştaki yol tazelemesi değil).
pub fn set_autostart(on: bool, explicit: bool) -> bool {
    #[cfg(windows)]
    {
        win::set_autostart(on, explicit)
    }
    #[cfg(not(windows))]
    {
        let _ = (on, explicit);
        true
    }
}


/// Öğeleri Geri Dönüşüm Kutusu'na gönder (asla kalıcı silme).
pub fn recycle(paths: &[String]) -> Result<(), String> {
    #[cfg(windows)]
    {
        win::recycle(paths)
    }
    #[cfg(not(windows))]
    {
        // Linux (deneme): freedesktop çöp kutusuna taşı
        let base = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))).ok_or(t!("Çöp kutusu bulunamadı", "Trash not found"))?;
        let files = base.join("Trash/files");
        std::fs::create_dir_all(&files).map_err(|e| e.to_string())?;
        for p in paths {
            let name = std::path::Path::new(p).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let t = crate::ops::unique_name(&files, &name);
            std::fs::rename(p, &t).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

/// Yerel sabit sürücü mü (Geri Dönüşüm Kutusu taraması için; ağ/USB/CD atlanır).
#[cfg(windows)]
pub fn is_fixed_drive(letter: char) -> bool {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    const DRIVE_FIXED: u32 = 3;
    let root: Vec<u16> = format!("{letter}:\\").encode_utf16().chain([0]).collect();
    unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_FIXED }
}

/// Oturumdaki kullanıcının SID'i ("S-1-5-21-…"). Geri Dönüşüm Kutusu'nda yalnızca bu
/// kullanıcının klasörü (`X:\$Recycle.Bin\<SID>`) okunur.
#[cfg(windows)]
pub fn current_user_sid() -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut tok: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok) == 0 {
            return None;
        }
        let mut need = 0u32;
        GetTokenInformation(tok, TokenUser, std::ptr::null_mut(), 0, &mut need);
        // u64 tampon: TOKEN_USER hizalaması için
        let mut buf = vec![0u64; (need as usize).div_ceil(8).max(1)];
        let ok = GetTokenInformation(tok, TokenUser, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut need);
        CloseHandle(tok);
        if ok == 0 {
            return None;
        }
        let tu = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut w: *mut u16 = std::ptr::null_mut();
        if ConvertSidToStringSidW(tu.User.Sid, &mut w) == 0 || w.is_null() {
            return None;
        }
        let mut n = 0;
        while *w.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(w, n));
        LocalFree(w.cast());
        s.starts_with("S-").then_some(s)
    }
}

/// Masaüstü klasörü (OneDrive'a taşınmış ya da yerelleştirilmiş olsa da doğru yol).
pub fn desktop_dir() -> Option<String> {
    if let Some(v) = std::env::var_os("BUL_DESKTOP") {
        return Some(v.to_string_lossy().to_string());
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Com::CoTaskMemFree;
        use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath};
        let mut w: *mut u16 = std::ptr::null_mut();
        let hr = SHGetKnownFolderPath(&FOLDERID_Desktop, 0, std::ptr::null_mut(), &mut w);
        let out = if hr >= 0 && !w.is_null() {
            let mut n = 0;
            while *w.add(n) != 0 {
                n += 1;
            }
            Some(String::from_utf16_lossy(std::slice::from_raw_parts(w, n)))
        } else {
            None
        };
        if !w.is_null() {
            CoTaskMemFree(w as *const _);
        }
        out.or_else(|| std::env::var_os("USERPROFILE").map(|h| std::path::Path::new(&h).join("Desktop").to_string_lossy().to_string()))
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join("Desktop").to_string_lossy().to_string())
    }
}

/// Taşı ama hedefte bir şey varsa asla üzerine yazma (Windows: MoveFileExW bayraksız).
pub fn move_no_replace(from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    if std::fs::symlink_metadata(to).is_ok() {
        return Err(t!("hedefte aynı adlı bir öğe var", "an item with the same name exists at the destination").into());
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
        let w = |p: &std::path::Path| -> Vec<u16> { p.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect() };
        let (a, b) = (w(from), w(to));
        // bayrak 0: MOVEFILE_REPLACE_EXISTING yok → hedef varsa başarısız olur
        if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 0) } == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        std::fs::rename(from, to).map_err(|e| e.to_string())
    }
}

/// Gezgin'de Geri Dönüşüm Kutusu'nu aç.
pub fn open_recycle_bin_in_explorer() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer.exe").arg("shell:RecycleBinFolder").creation_flags(0x0800_0000).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        Err(t!("Yalnızca Windows'ta", "Windows only").into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// F9 hatası: kilitli pencere odak kaybedince "görünür ama ön planda değil" olur; eskiden bu
    /// durumda F9 pencereyi gizlemek yerine yeniden "gösteriyordu" (sıfırlama + ikinci F9).
    #[test]
    fn f9_hides_a_visible_locked_window_even_when_unfocused() {
        use ToggleAct::*;
        // kilitli
        assert_eq!(toggle_decision(true, true, true), Hide);
        assert_eq!(toggle_decision(true, false, true), Hide, "kilitli + odaksız + görünür: ilk F9 gizler");
        assert_eq!(toggle_decision(false, false, true), Show);
        // kilitsiz davranış aynen
        assert_eq!(toggle_decision(true, true, false), Hide);
        assert_eq!(toggle_decision(true, false, false), Show, "kilitsiz: görünür ama ön planda değilse öne getir");
        assert_eq!(toggle_decision(false, false, false), Show);
        assert_eq!(toggle_decision(false, true, false), Show);
    }

    #[test]
    fn lock_flag_roundtrip() {
        // süreç başlarken kilit kapalı (kalıcı değil)
        assert!(!is_locked(), "başlangıçta kilit kapalı");
        set_locked(true);
        assert!(is_locked());
        set_locked(false);
        assert!(!is_locked());
    }

    #[test]
    fn dragged_position_is_kept_on_screen() {
        let work = (0, 0, 1920, 1040);
        assert_eq!(clamp_to_work(300, 200, 700, 400, work), (300, 200), "ekran içinde: dokunma");
        assert_eq!(clamp_to_work(-500, -50, 700, 400, work), (0, 0), "sol/üst taşma");
        assert_eq!(clamp_to_work(1800, 900, 700, 400, work), (1220, 640), "sağ/alt taşma");
        // ikinci monitör solda (negatif koordinat)
        let left = (-1920, 0, 0, 1080);
        assert_eq!(clamp_to_work(-1000, 100, 700, 400, left), (-1000, 100));
        assert_eq!(clamp_to_work(-300, 100, 700, 400, left), (-700, 100));
        // pencere alandan büyükse sol-üste hizalanır
        assert_eq!(clamp_to_work(50, 50, 3000, 2000, work), (0, 0));
    }

    #[test]
    fn unlocked_show_puts_the_search_icon_under_the_cursor() {
        let work = (0, 0, 1920, 1040);
        // imleç (800, 400), %100: sol-üst = imleç - (26, 28)
        assert_eq!(place_at_cursor((800, 400), 700, 400, 96, work), (774, 372));
        // %150: ofset 1,5 kat (fiziksel piksel)
        assert_eq!(place_at_cursor((800, 400), 1050, 600, 144, work), (761, 358));
        // %200
        assert_eq!(place_at_cursor((800, 400), 1000, 600, 192, work), (748, 344));
        // dpi bilinmiyorsa %100 varsayılır
        assert_eq!(place_at_cursor((800, 400), 700, 400, 0, work), (774, 372));
    }

    #[test]
    fn cursor_placement_stays_inside_the_work_area() {
        let work = (0, 0, 1920, 1040); // görev çubuğu altta
        // sağ alt köşeye yakın imleç: pencere içeri alınır
        assert_eq!(place_at_cursor((1900, 1030), 700, 400, 96, work), (1220, 640));
        // sol üst köşe: imleç simgenin solunda/üstünde kalır ama pencere taşmaz
        assert_eq!(place_at_cursor((3, 2), 700, 400, 96, work), (0, 0));
        // soldaki ikinci monitör (negatif koordinatlar), sağda görev çubuğu yok
        let left = (-2560, 0, -640, 1400);
        assert_eq!(place_at_cursor((-1500, 300), 700, 400, 96, left), (-1526, 272));
        assert_eq!(place_at_cursor((-700, 1300), 700, 400, 96, left), (-1340, 1000));
        // üstte görev çubuğu olan monitör
        let top_bar = (0, 48, 1920, 1080);
        assert_eq!(place_at_cursor((100, 50), 700, 400, 96, top_bar), (74, 48));
        // pencere çalışma alanından büyükse sol-üste
        assert_eq!(place_at_cursor((100, 100), 3000, 2000, 96, work), (0, 0));
    }

    #[test]
    fn explorer_menu_registry() {
        let exe = "C:\\Program Files\\Fastplorer\\Fastplorer.exe";
        assert_eq!(explorer_menu_command(exe, "%V"), "\"C:\\Program Files\\Fastplorer\\Fastplorer.exe\" --open \"%V\"");
        assert_eq!(explorer_menu_command("\"C:\\a.exe\"", "%1"), "\"C:\\a.exe\" --open \"%1\"");
        let e = explorer_menu_entries(exe);
        let keys: Vec<&str> = e.iter().map(|x| x.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "Software\\Classes\\Directory\\shell\\Fastplorer",
                "Software\\Classes\\Directory\\Background\\shell\\Fastplorer",
                "Software\\Classes\\Drive\\shell\\Fastplorer",
                "Software\\Classes\\*\\shell\\Fastplorer",
            ]
        );
        // yalnızca kullanıcı anahtarları (HKCU'ya göre), hepsi "Fastplorer" adlı kendi anahtarımız
        assert!(e.iter().all(|x| x.key.starts_with("Software\\Classes\\") && x.key.ends_with("\\shell\\Fastplorer")));
        assert!(e[..3].iter().all(|x| x.command.ends_with("--open \"%V\"")));
        assert!(e[3].command.ends_with("--open \"%1\""));
        assert!(e.iter().all(|x| x.icon == format!("{exe},0") && x.command.starts_with(&format!("\"{exe}\""))));
        assert!(e.iter().all(|x| x.label == t!("Fastplorer ile aç", "Open in Fastplorer")));
        // komut satırı Explorer'dan gelince "--open" argümanı doğru ayrışır
        let args: Vec<String> = ["x.exe", "--open", "D:\\Proje Klasörü"].iter().map(|s| s.to_string()).collect();
        assert_eq!(crate::startup::open_arg(&args).as_deref(), Some("D:\\Proje Klasörü"));
    }

    #[test]
    fn autostart_value_is_quoted() {
        assert_eq!(autostart_command("C:\\Users\\Ali Veli\\Downloads\\Fastplorer.exe"), "\"C:\\Users\\Ali Veli\\Downloads\\Fastplorer.exe\" --hidden");
        assert_eq!(autostart_command("\"C:\\a.exe\""), "\"C:\\a.exe\" --hidden");
    }
}

#[cfg(test)]
mod heal_tests {
    use super::*;
    use std::cell::RefCell;

    struct Fake {
        entries: RefCell<Vec<RegisteredMenu>>,
        writes: RefCell<usize>,
    }
    impl Fake {
        fn with(exe: Option<&str>) -> Fake {
            let entries = explorer_menu_entries(exe.unwrap_or("x"))
                .iter()
                .map(|e| {
                    if exe.is_some() {
                        RegisteredMenu { command: Some(e.command.clone()), icon: Some(e.icon.clone()) }
                    } else {
                        RegisteredMenu::default()
                    }
                })
                .collect();
            Fake { entries: RefCell::new(entries), writes: RefCell::new(0) }
        }
    }
    impl MenuRegistry for Fake {
        fn read(&self) -> Vec<RegisteredMenu> {
            self.entries.borrow().clone()
        }
        fn write_all(&self, exe: &str) -> bool {
            *self.writes.borrow_mut() += 1;
            *self.entries.borrow_mut() = explorer_menu_entries(exe)
                .iter()
                .map(|e| RegisteredMenu { command: Some(e.command.clone()), icon: Some(e.icon.clone()) })
                .collect();
            true
        }
    }

    const CUR: &str = r"C:\Users\PC\Desktop\RANDOM\Fastplorer-0.10.9.exe";
    const OLD: &str = r"C:\Users\PC\Desktop\Fastplorer-0.10.7.exe";

    #[test]
    fn path_equal_writes_nothing() {
        let f = Fake::with(Some(CUR));
        let (d, w) = heal_explorer_menu(true, CUR, &f, &|_| true);
        assert_eq!((d, w), (HealDecision::UpToDate, false));
        assert_eq!(*f.writes.borrow(), 0);
        // büyük/küçük harf ve / farkı önemsiz
        let (d, _) = heal_explorer_menu(true, r"c:/users/pc/desktop/random/FASTPLORER-0.10.9.EXE", &f, &|_| true);
        assert_eq!(d, HealDecision::UpToDate);
    }

    #[test]
    fn path_differs_rewrites_all_once() {
        let f = Fake::with(Some(r"C:\Users\PC\Desktop\RANDOM\Fastplorer-0.10.8.exe"));
        let (d, w) = heal_explorer_menu(true, CUR, &f, &|_| true);
        assert_eq!((d, w), (HealDecision::PathDiffers, true));
        assert_eq!(*f.writes.borrow(), 1);
        // ikinci açılış: artık güncel, yazma yok (idempotent)
        let (d, w) = heal_explorer_menu(true, CUR, &f, &|_| true);
        assert_eq!((d, w), (HealDecision::UpToDate, false));
        assert_eq!(*f.writes.borrow(), 1);
    }

    #[test]
    fn missing_exe_rewrites() {
        let f = Fake::with(Some(OLD));
        let exists = |p: &str| !p.eq_ignore_ascii_case(OLD);
        let (d, w) = heal_explorer_menu(true, CUR, &f, &exists);
        assert_eq!((d, w), (HealDecision::ExeMissing, true));
        assert!(f.entries.borrow().iter().all(|e| e.command.as_deref().unwrap().starts_with(&format!("\"{CUR}\""))));
        assert!(f.entries.borrow().iter().all(|e| e.icon.as_deref() == Some(format!("{CUR},0").as_str())));
    }

    #[test]
    fn missing_keys_recreated_when_setting_on() {
        let f = Fake::with(None);
        let (d, w) = heal_explorer_menu(true, CUR, &f, &|_| true);
        assert_eq!((d, w), (HealDecision::KeysMissing, true));
        // yalnızca bir girdinin komutu eksik
        let f = Fake::with(Some(CUR));
        f.entries.borrow_mut()[2].command = None;
        let (d, w) = heal_explorer_menu(true, CUR, &f, &|_| true);
        assert_eq!((d, w), (HealDecision::KeysMissing, true));
    }

    #[test]
    fn setting_off_does_nothing() {
        for exe in [Some(OLD), None] {
            let f = Fake::with(exe);
            let (d, w) = heal_explorer_menu(false, CUR, &f, &|_| false);
            assert_eq!((d, w), (HealDecision::SettingOff, false));
            assert_eq!(*f.writes.borrow(), 0);
        }
    }

    #[test]
    fn parses_registered_paths() {
        assert_eq!(exe_from_command(r#""C:\Users\PC\Desktop\Fastplorer-0.10.7.exe" --open "%V""#).as_deref(), Some(OLD));
        assert_eq!(exe_from_command(r#""C:\Users\PC\Desktop\Fastplorer-0.10.7.exe" --open "%1""#).as_deref(), Some(OLD));
        assert_eq!(exe_from_icon(r"C:\Users\PC\Desktop\Fastplorer-0.10.7.exe,0").as_deref(), Some(OLD));
        assert_eq!(norm_path(r"\\?\C:\A\b.exe"), r"c:\a\b.exe");
    }
}

/// Kurulum: çalışan örneğin tepsi penceresine çıkış isteği gönderir. Gönderildiyse `true`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn request_quit_running_instance() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_APP};
        let cls = win::wide(win::TRAY_CLASS);
        let w = unsafe { FindWindowW(cls.as_ptr(), std::ptr::null()) };
        if w.is_null() {
            return false;
        }
        unsafe { PostMessageW(w, WM_APP + 21, 0, 0) != 0 }
    }
    #[cfg(not(windows))]
    false
}

/// Kurulum: çalışan örneği (tepsi penceresinin süreci) kapatır; yalnızca exe adı "fastplorer" ile
/// başlıyorsa. Eski sürümler çıkış isteğini anlamadığı için son çare.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn terminate_running_instance() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE};
        use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
        unsafe {
            let cls = win::wide(win::TRAY_CLASS);
            let w = FindWindowW(cls.as_ptr(), std::ptr::null());
            if w.is_null() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(w, &mut pid);
            if pid == 0 {
                return false;
            }
            let p = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() {
                return false;
            }
            let mut buf = [0u16; 1024];
            let mut n = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut n) != 0;
            let name = String::from_utf16_lossy(&buf[..n as usize]).to_lowercase();
            let is_fp = ok && name.rsplit(['\\', '/']).next().is_some_and(|f| f.starts_with("fastplorer"));
            let done = is_fp && TerminateProcess(p, 0) != 0;
            CloseHandle(p);
            if done {
                crate::startup::log("kurulum: çalışan eski Fastplorer örneği kapatıldı");
            }
            done
        }
    }
    #[cfg(not(windows))]
    false
}

/// Çalışan örneğin (tepsi penceresi) exe yolu; yoksa None.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn running_instance_exe() -> Option<String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
        use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
        unsafe {
            let cls = win::wide(win::TRAY_CLASS);
            let w = FindWindowW(cls.as_ptr(), std::ptr::null());
            if w.is_null() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(w, &mut pid);
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut n = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut n) != 0;
            CloseHandle(p);
            ok.then(|| String::from_utf16_lossy(&buf[..n as usize]))
        }
    }
    #[cfg(not(windows))]
    None
}
