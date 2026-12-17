//! Signale ohne libc-Crate: SIGTERM, SIGINT und SIGHUP beenden kaskade sauber (Tor und VPN werden
//! getrennt, statt mit dem Prozess einfach stehen zu bleiben). Ohne Fenster holt SIGUSR1 eine neue
//! Route. Die Handler setzen nur Merker; die Hauptschleife fragt sie ab.

use std::sync::atomic::{AtomicBool, Ordering};

static STOP: AtomicBool = AtomicBool::new(false);
static NEW_ROUTE: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
mod sys {
    pub const SIGHUP: i32 = 1;
    pub const SIGINT: i32 = 2;
    pub const SIGTERM: i32 = 15;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    pub const SIGUSR1: i32 = 10;
    /// macOS und die BSDs.
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    pub const SIGUSR1: i32 = 30;

    extern "C" {
        /// BSD-Semantik (glibc, musl, macOS): Der Handler bleibt installiert, Systemaufrufe laufen weiter.
        pub fn signal(signum: i32, handler: extern "C" fn(i32)) -> usize;
    }
}

#[cfg(windows)]
mod win {
    /// Strg+C, Strg+Pause, Fenster schließen.
    pub type Handler = extern "system" fn(u32) -> i32;
    pub const CTRL_CLOSE_EVENT: u32 = 2;

    #[link(name = "kernel32")]
    extern "system" {
        pub fn SetConsoleCtrlHandler(handler: Option<Handler>, add: i32) -> i32;
    }
}

#[cfg(unix)]
extern "C" fn on_stop(_: i32) {
    STOP.store(true, Ordering::SeqCst);
}

/// Windows ruft das in einem eigenen Thread auf. Beim Schließen des Fensters endet der Prozess,
/// sobald der Handler zurückkehrt: kurz warten, damit die Hauptschleife Tor noch beendet.
#[cfg(windows)]
extern "system" fn on_console(kind: u32) -> i32 {
    STOP.store(true, Ordering::SeqCst);
    if kind == win::CTRL_CLOSE_EVENT {
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
    1
}

#[cfg(unix)]
extern "C" fn on_new_route(_: i32) {
    NEW_ROUTE.store(true, Ordering::SeqCst);
}

/// SIGTERM, SIGINT und SIGHUP (Windows: Strg+C und Fenster schließen): sauber beenden.
pub fn install_stop() {
    #[cfg(unix)]
    for s in [sys::SIGHUP, sys::SIGINT, sys::SIGTERM] {
        // SAFETY: Der Handler speichert nur in ein AtomicBool, das ist async-signal-sicher.
        unsafe {
            sys::signal(s, on_stop);
        }
    }
    // SAFETY: on_console hat die verlangte Signatur und lebt so lange wie das Programm.
    #[cfg(windows)]
    unsafe {
        win::SetConsoleCtrlHandler(Some(on_console), 1);
    }
}

/// SIGUSR1: neue Route (nur ohne Fenster; sonst bleibt es beim Standard, also Beenden).
pub fn install_new_route() {
    #[cfg(unix)]
    // SAFETY: wie oben.
    unsafe {
        sys::signal(sys::SIGUSR1, on_new_route);
    }
}

pub fn stop_requested() -> bool {
    STOP.load(Ordering::SeqCst)
}

/// War SIGUSR1 da? Setzt den Merker zurück.
pub fn take_new_route() -> bool {
    NEW_ROUTE.swap(false, Ordering::SeqCst)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Nur SIGUSR1: Handler für SIGINT/SIGTERM würden Strg+C im Testlauf schlucken.
    #[test]
    fn usr1_asks_for_a_new_route() {
        install_new_route();
        assert!(!take_new_route());
        let pid = std::process::id().to_string();
        let ok = std::process::Command::new("kill").args(["-USR1", &pid]).status().expect("kill").success();
        assert!(ok);
        // Das Signal kommt asynchron an.
        let start = std::time::Instant::now();
        while !NEW_ROUTE.load(Ordering::SeqCst) && start.elapsed() < std::time::Duration::from_secs(5) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(take_new_route(), "SIGUSR1 kam nicht an");
        assert!(!take_new_route(), "Merker wird zurückgesetzt");
        assert!(!stop_requested());
    }
}
