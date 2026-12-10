//! v0.10.10 kendi kendine kurulum: Fastplorer her zaman `%USERPROFILE%\bin\Fastplorer.exe`
//! konumundan çalışır. Başka bir yerden başlatılırsa kendini oraya kopyalar (eski/aynı sürümse),
//! bin kopyasını aynı argümanlarla başlatır ve çıkar. Karar mantığı sistem çağrılarından ayrıdır
//! (testlerde sahte `InstallEnv`).
#![cfg_attr(not(windows), allow(dead_code))]

/// Exe içine gömülen sürüm işareti: bin kopyasının sürümü, onu çalıştırmadan baytlarından okunur.
/// (Eski sürümler bu işareti taşımaz → "bilinmiyor" = daha eski sayılır.)
pub const VERSION_TAG: &str = concat!("FASTPLORER-VERSION-TAG:", env!("CARGO_PKG_VERSION"), ";");

pub const GUARD_ARG: &str = "--from-installer";

/// Dosya içeriğindeki sürüm işareti.
pub fn embedded_version(bytes: &[u8]) -> Option<Vec<u32>> {
    let tag = b"FASTPLORER-VERSION-TAG:";
    let mut i = 0;
    while i + tag.len() < bytes.len() {
        if &bytes[i..i + tag.len()] == tag {
            let rest = &bytes[i + tag.len()..];
            let end = rest.iter().position(|&b| b == b';')?;
            let s = std::str::from_utf8(&rest[..end]).ok()?;
            let parts: Option<Vec<u32>> = s.split('.').map(|p| p.parse().ok()).collect();
            return parts.filter(|p| !p.is_empty());
        }
        i += 1;
    }
    None
}

pub fn own_version() -> Vec<u32> {
    env!("CARGO_PKG_VERSION").split('.').filter_map(|p| p.parse().ok()).collect()
}

/// Yol karşılaştırma: 0.10.9 `norm_path` (büyük/küçük harf, `/`, `\\?\`).
pub fn same_path(a: &str, b: &str) -> bool {
    crate::platform::norm_path(a) == crate::platform::norm_path(b)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallDecision {
    /// Zaten bin'den çalışıyor ya da koruma argümanı var: kurulum yok.
    NoOp,
    /// Bin kopyası yok ya da eski ya da aynı sürüm ama farklı bayt: kopyala ve bin'i başlat.
    CopyAndRelaunch,
    /// Bin kopyası daha yeni: üzerine yazma, bin'i başlat.
    RelaunchOnly,
}

pub fn decide(running_exe: &str, bin_exe: &str, guard: bool, bin: Option<&[u8]>, running: &[u8]) -> InstallDecision {
    if guard || same_path(running_exe, bin_exe) {
        return InstallDecision::NoOp;
    }
    let Some(bin) = bin else { return InstallDecision::CopyAndRelaunch };
    let own = embedded_version(running).unwrap_or_else(own_version);
    match embedded_version(bin) {
        Some(v) if v > own => InstallDecision::RelaunchOnly,
        Some(v) if v == own && bin == running => InstallDecision::RelaunchOnly,
        _ => InstallDecision::CopyAndRelaunch,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallOutcome {
    /// Kurulum denenmedi (bin'den çalışıyor / koruma).
    Continue,
    /// Bin kopyası başlatıldı: bu süreç çıkmalı.
    Relaunched,
    /// Kopyalama ya da başlatma başarısız: bulunduğu yerden devam.
    Fallback,
}

/// Sistem işlemleri (testlerde sahte).
pub trait InstallEnv {
    fn running_exe(&self) -> Option<String>;
    fn bin_exe(&self) -> Option<String>;
    fn read(&self, path: &str) -> Option<Vec<u8>>;
    /// Bin klasörünü oluştur ve `src` içeriğini `bin` üzerine yaz (kilitliyse çalışan bin örneğine
    /// çıkmasını söyleyip birkaç saniye yeniden dener).
    fn copy_to_bin(&self, src: &str, bin: &str) -> Result<(), String>;
    /// Bin exe'yi verilen argümanlarla başlat.
    fn launch(&self, bin: &str, args: &[String]) -> Result<(), String>;
    fn log(&self, msg: &str);
    /// Çalışan başka bir örneğin exe yolu (varsa).
    fn running_instance_exe(&self) -> Option<String> {
        None
    }
    /// Çalışan örneğe çıkmasını söyle ve çıkmasını bekle (en fazla birkaç saniye).
    fn quit_running_instance(&self) {}
}

/// Kurulum akışı. `args`: program adı hariç argümanlar.
pub fn run_install(env: &dyn InstallEnv, args: &[String]) -> InstallOutcome {
    let guard = args.iter().any(|a| a == GUARD_ARG);
    if guard {
        return InstallOutcome::Continue;
    }
    let (Some(running), Some(bin)) = (env.running_exe(), env.bin_exe()) else {
        return InstallOutcome::Continue;
    };
    if same_path(&running, &bin) {
        return InstallOutcome::Continue;
    }
    let running_bytes = env.read(&running).unwrap_or_default();
    let bin_bytes = env.read(&bin);
    match decide(&running, &bin, guard, bin_bytes.as_deref(), &running_bytes) {
        InstallDecision::NoOp => InstallOutcome::Continue,
        d => {
            if d == InstallDecision::CopyAndRelaunch {
                if let Err(e) = env.copy_to_bin(&running, &bin) {
                    env.log(&format!("bin klasörüne kurulamadı ({bin}): {e}; bulunduğu yerden devam"));
                    return InstallOutcome::Fallback;
                }
                env.log(&format!("bin klasörüne kuruldu: {bin}"));
                // bin örneği Ayarlar'da bir kez not göstersin
                let _ = std::fs::write(installed_marker(), &bin);

            } else {
                env.log(&format!("bin kopyası daha yeni ya da aynı: üzerine yazılmadı, {bin} başlatılıyor"));
            }
            // Bin dışında çalışan eski bir örnek varsa (ör. Masaüstü'nden), bin kopyası tek örnek
            // denetiminde ona "göster" deyip çıkardı: önce o örneği kapat.
            if let Some(other) = env.running_instance_exe()
                && !same_path(&other, &bin)
            {
                env.log(&format!("bin dışında çalışan örnek kapatılıyor: {other}"));
                env.quit_running_instance();
            }
            let mut fwd: Vec<String> = args.to_vec();
            fwd.push(GUARD_ARG.to_string());
            match env.launch(&bin, &fwd) {
                Ok(()) => InstallOutcome::Relaunched,
                Err(e) => {
                    env.log(&format!("bin kopyası başlatılamadı ({bin}): {e}; bulunduğu yerden devam"));
                    InstallOutcome::Fallback
                }
            }
        }
    }
}

/// `%USERPROFILE%\bin\Fastplorer.exe`
pub fn bin_exe_path() -> Option<String> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    Some(std::path::Path::new(&home).join("bin").join("Fastplorer.exe").to_string_lossy().to_string())
}

/// Kayıt defteri hedefleri (sağ tık menüsü, otomatik başlatma) için exe: bin kopyası varsa o,
/// yoksa (kurulum başarısız) şu anki exe.
pub fn registry_exe_path() -> Option<String> {
    if let Some(b) = bin_exe_path()
        && std::path::Path::new(&b).is_file()
    {
        return Some(b);
    }
    crate::platform::current_exe_path()
}

/// Sürüm işaretini exe'ye gömer (derleyici atmasın diye `#[used]`).
#[used]
pub static EMBEDDED: [u8; VERSION_TAG.len()] = {
    let b = VERSION_TAG.as_bytes();
    let mut a = [0u8; VERSION_TAG.len()];
    let mut i = 0;
    while i < b.len() {
        a[i] = b[i];
        i += 1;
    }
    a
};

#[cfg(windows)]
pub struct WinEnv;

#[cfg(windows)]
impl InstallEnv for WinEnv {
    fn running_exe(&self) -> Option<String> {
        crate::platform::current_exe_path()
    }
    fn bin_exe(&self) -> Option<String> {
        bin_exe_path()
    }
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }
    fn copy_to_bin(&self, src: &str, bin: &str) -> Result<(), String> {
        if let Some(d) = std::path::Path::new(bin).parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("klasör oluşturulamadı: {e}"))?;
        }
        // önce geçici ada yaz, sonra yerine taşı: yarım kopya kalmasın
        let tmp = format!("{bin}.new");
        std::fs::copy(src, &tmp).map_err(|e| format!("kopyalanamadı: {e}"))?;
        let mut last = String::new();
        let mut asked_quit = false;
        for attempt in 0..20 {
            match std::fs::rename(&tmp, bin) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    last = e.to_string();
                    if !asked_quit {
                        // bin kopyası çalışan bir örnek tarafından kilitli olabilir: çıkmasını iste
                        asked_quit = true;
                        if crate::platform::request_quit_running_instance() {
                            self.log("çalışan Fastplorer örneğine çıkması söylendi (bin kopyası güncellenecek)");
                        }
                    }
                    // eski sürümler (≤0.10.9) çıkış isteğini anlamaz: ~3 sn sonra o örneği kapat
                    if attempt == 12 {
                        crate::platform::terminate_running_instance();
                    }
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            }
        }
        let _ = std::fs::remove_file(&tmp);
        Err(last)
    }
    fn launch(&self, bin: &str, args: &[String]) -> Result<(), String> {
        std::process::Command::new(bin).args(args).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    fn log(&self, msg: &str) {
        crate::startup::log(msg);
    }
    fn running_instance_exe(&self) -> Option<String> {
        crate::platform::running_instance_exe()
    }
    fn quit_running_instance(&self) {
        crate::platform::request_quit_running_instance();
        for i in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            if crate::platform::running_instance_exe().is_none() {
                return;
            }
            if i == 12 {
                crate::platform::terminate_running_instance();
            }
        }
    }
}

fn installed_marker() -> std::path::PathBuf {
    crate::util::data_dir().join("bin-installed.note")
}

/// Kurulum notu (bir kez): varsa bin yolunu döndürür ve işareti siler.
pub fn take_installed_note() -> Option<String> {
    let p = installed_marker();
    let s = std::fs::read_to_string(&p).ok()?;
    let _ = std::fs::remove_file(&p);
    Some(s.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn exe(v: &str, body: &str) -> Vec<u8> {
        format!("MZ....FASTPLORER-VERSION-TAG:{v};....{body}").into_bytes()
    }

    struct Fake {
        running: String,
        bin: String,
        running_bytes: Vec<u8>,
        bin_bytes: Option<Vec<u8>>,
        copy_fails: bool,
        copies: RefCell<u32>,
        launches: RefCell<Vec<(String, Vec<String>)>>,
    }
    impl Fake {
        fn new(running: &str, bin_bytes: Option<Vec<u8>>) -> Fake {
            Fake {
                running: running.into(),
                bin: r"C:\Users\PC\bin\Fastplorer.exe".into(),
                running_bytes: exe("0.10.10", "new"),
                bin_bytes,
                copy_fails: false,
                copies: RefCell::new(0),
                launches: RefCell::new(vec![]),
            }
        }
    }
    impl InstallEnv for Fake {
        fn running_exe(&self) -> Option<String> {
            Some(self.running.clone())
        }
        fn bin_exe(&self) -> Option<String> {
            Some(self.bin.clone())
        }
        fn read(&self, p: &str) -> Option<Vec<u8>> {
            if same_path(p, &self.bin) { self.bin_bytes.clone() } else { Some(self.running_bytes.clone()) }
        }
        fn copy_to_bin(&self, _s: &str, _b: &str) -> Result<(), String> {
            *self.copies.borrow_mut() += 1;
            if self.copy_fails { Err("erişim reddedildi".into()) } else { Ok(()) }
        }
        fn launch(&self, b: &str, a: &[String]) -> Result<(), String> {
            self.launches.borrow_mut().push((b.into(), a.to_vec()));
            Ok(())
        }
        fn log(&self, _m: &str) {}
    }

    const DESKTOP: &str = r"C:\Users\PC\Desktop\RANDOM\Fastplorer-0.10.10.exe";
    const BIN: &str = r"C:\Users\PC\bin\Fastplorer.exe";

    #[test]
    fn already_in_bin_is_noop() {
        let f = Fake::new(r"c:/users/pc/BIN/fastplorer.exe", Some(exe("0.10.10", "new")));
        assert_eq!(run_install(&f, &[]), InstallOutcome::Continue);
        assert_eq!(*f.copies.borrow(), 0);
        assert!(f.launches.borrow().is_empty());
    }

    #[test]
    fn guard_arg_never_installs() {
        let f = Fake::new(DESKTOP, None);
        assert_eq!(run_install(&f, &[GUARD_ARG.into()]), InstallOutcome::Continue);
        assert_eq!(*f.copies.borrow(), 0);
    }

    #[test]
    fn missing_bin_copy_copies_and_relaunches_with_args() {
        let f = Fake::new(DESKTOP, None);
        let args = vec!["--open".to_string(), r"D:\Proje".to_string()];
        assert_eq!(run_install(&f, &args), InstallOutcome::Relaunched);
        assert_eq!(*f.copies.borrow(), 1);
        let l = f.launches.borrow();
        assert_eq!(l[0].0, BIN);
        assert_eq!(l[0].1, vec!["--open".to_string(), r"D:\Proje".to_string(), GUARD_ARG.to_string()]);
    }

    #[test]
    fn older_bin_copy_is_replaced() {
        for old in [Some(exe("0.10.9", "old")), Some(b"MZ eski surum isaretsiz".to_vec())] {
            let f = Fake::new(DESKTOP, old);
            assert_eq!(run_install(&f, &[]), InstallOutcome::Relaunched);
            assert_eq!(*f.copies.borrow(), 1);
        }
    }

    #[test]
    fn newer_bin_copy_is_not_downgraded() {
        let f = Fake::new(DESKTOP, Some(exe("0.11.0", "newer")));
        assert_eq!(run_install(&f, &[]), InstallOutcome::Relaunched);
        assert_eq!(*f.copies.borrow(), 0);
        assert_eq!(f.launches.borrow().len(), 1);
    }

    #[test]
    fn same_version_different_bytes_copies_same_bytes_does_not() {
        let f = Fake::new(DESKTOP, Some(exe("0.10.10", "other build")));
        assert_eq!(run_install(&f, &[]), InstallOutcome::Relaunched);
        assert_eq!(*f.copies.borrow(), 1);
        let f = Fake::new(DESKTOP, Some(exe("0.10.10", "new")));
        assert_eq!(run_install(&f, &[]), InstallOutcome::Relaunched);
        assert_eq!(*f.copies.borrow(), 0);
    }

    #[test]
    fn copy_failure_falls_back_to_running_in_place() {
        let mut f = Fake::new(DESKTOP, None);
        f.copy_fails = true;
        assert_eq!(run_install(&f, &[]), InstallOutcome::Fallback);
        assert!(f.launches.borrow().is_empty());
    }

    #[test]
    fn version_tag_is_embedded_in_this_build() {
        assert_eq!(embedded_version(VERSION_TAG.as_bytes()), Some(own_version()));
    }
}

