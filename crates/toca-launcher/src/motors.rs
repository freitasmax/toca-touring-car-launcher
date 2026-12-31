//! The pads XInput doesn't know (a DualSense and others) in the launcher's
//! window: which is connected, its buttons, and the rumble test. Through
//! the game's own `SDL3.dll`, on a thread that ends with the window: by the
//! time the game starts the pads are all its own.

use std::ffi::{CStr, c_char, c_void};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{JoinHandle, spawn};
use std::time::{Duration, Instant};

use rea_launcher::pad;
use rea_launcher_win32::wide::wide;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

const SDL_INIT_GAMEPAD: u32 = 0x2000;
/// `SDL_GamepadType`: Xbox 360 and One, which XInput takes care of.
const XBOX: std::ops::RangeInclusive<i32> = 2..=3;
/// PlayStation 3, 4 and 5.
const PLAYSTATION: std::ops::RangeInclusive<i32> = 4..=6;
const DUALSENSE: i32 = 6;

/// How long a test shakes the pad.
pub const TEST: Duration = Duration::from_millis(500);

/// `SDL_GamepadButton`'s order, as XInput's bits. The guide button has none.
const BUTTONS: [u16; 15] = [
    pad::A,
    pad::B,
    pad::X,
    pad::Y,
    pad::BACK,
    0,
    pad::START,
    pad::LEFT_THUMB,
    pad::RIGHT_THUMB,
    pad::LEFT_SHOULDER,
    pad::RIGHT_SHOULDER,
    pad::DPAD_UP,
    pad::DPAD_DOWN,
    pad::DPAD_LEFT,
    pad::DPAD_RIGHT,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Other {
    DualSense,
    PlayStation,
    Unknown,
}

macro_rules! sdl {
    ($($name:ident: $symbol:literal fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        struct Sdl { $($name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)* }

        impl Sdl {
            fn load(dll: &Path) -> Option<Sdl> {
                // SAFETY: the game's own SDL3.dll, by its full path; each
                // function has the type SDL 3 gives it.
                unsafe {
                    let module = LoadLibraryW(wide(dll.as_os_str()).as_ptr());
                    if module.is_null() {
                        return None;
                    }
                    Some(Sdl { $($name: std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "C" fn($($arg),*) $(-> $ret)?,
                    >(GetProcAddress(module, $symbol.as_ptr().cast())?),)* })
                }
            }
        }
    };
}

sdl! {
    set_main_ready: c"SDL_SetMainReady" fn();
    set_hint: c"SDL_SetHint" fn(*const c_char, *const c_char) -> bool;
    init: c"SDL_Init" fn(u32) -> bool;
    quit: c"SDL_Quit" fn();
    pump: c"SDL_PumpEvents" fn();
    flush: c"SDL_FlushEvents" fn(u32, u32);
    free: c"SDL_free" fn(*mut c_void);
    pads: c"SDL_GetGamepads" fn(*mut i32) -> *mut u32;
    kind: c"SDL_GetGamepadTypeForID" fn(u32) -> i32;
    open: c"SDL_OpenGamepad" fn(u32) -> *mut c_void;
    close: c"SDL_CloseGamepad" fn(*mut c_void);
    connected: c"SDL_GamepadConnected" fn(*mut c_void) -> bool;
    button: c"SDL_GetGamepadButton" fn(*mut c_void, i32) -> bool;
    rumble: c"SDL_RumbleGamepad" fn(*mut c_void, u16, u16, u32) -> bool;
}

/// A test asked for: the motors' speed, and where to say it was taken.
type Test = (u16, Sender<bool>);

/// The thread; it ends, its pad closed, when this is dropped.
pub struct Motors {
    /// 0, or one more than the pad's kind.
    seen: Arc<AtomicU32>,
    buttons: Arc<AtomicU16>,
    tests: Option<Sender<Test>>,
    thread: Option<JoinHandle<()>>,
}

impl Motors {
    pub fn start(dll: &Path) -> Motors {
        let (seen, buttons) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU16::new(0)));
        let (tests, asked) = channel();
        let (dll, kind, held) = (dll.to_owned(), seen.clone(), buttons.clone());
        let thread = spawn(move || {
            if let Some(sdl) = Sdl::load(&dll) {
                run(&sdl, &kind, &held, &asked);
            }
        });
        Motors {
            seen,
            buttons,
            tests: Some(tests),
            thread: Some(thread),
        }
    }

    /// The pad connected now, Xbox ones aside.
    pub fn pad(&self) -> Option<Other> {
        let kind = self.seen.load(Relaxed).checked_sub(1)?;
        Some(match kind as i32 {
            DUALSENSE => Other::DualSense,
            kind if PLAYSTATION.contains(&kind) => Other::PlayStation,
            _ => Other::Unknown,
        })
    }

    /// Its buttons, as XInput's bits.
    pub fn buttons(&self) -> u16 {
        self.buttons.load(Relaxed)
    }

    /// Shakes the pad; whether it took it.
    pub fn test(&self, speed: u16) -> bool {
        let (tell, told) = channel();
        let sent = self.tests.as_ref().map(|t| t.send((speed, tell)));
        matches!(sent, Some(Ok(()))) && told.recv_timeout(Duration::from_secs(1)).unwrap_or(false)
    }
}

impl Drop for Motors {
    fn drop(&mut self) {
        // The thread's channel closes: it stops the motors and returns.
        self.tests = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The first pad XInput leaves to SDL, and its kind.
fn other(sdl: &Sdl) -> Option<(u32, i32)> {
    let mut count = 0;
    // SAFETY: SDL is up, on this thread; the list has `count` ids and is
    // freed once.
    unsafe {
        let list = (sdl.pads)(&mut count);
        if list.is_null() {
            return None;
        }
        let ids = std::slice::from_raw_parts(list, count.max(0) as usize).to_vec();
        (sdl.free)(list.cast());
        ids.into_iter()
            .map(|id| (id, (sdl.kind)(id)))
            .find(|(_, kind)| !XBOX.contains(kind))
    }
}

fn run(sdl: &Sdl, seen: &AtomicU32, held: &AtomicU16, asked: &Receiver<Test>) {
    let hint = |name: &CStr, value: &CStr| {
        // SAFETY: two C strings, copied by SDL.
        unsafe { (sdl.set_hint)(name.as_ptr(), value.as_ptr()) };
    };
    hint(c"SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", c"1");
    hint(c"SDL_NO_SIGNAL_HANDLERS", c"1");
    // SAFETY: everything SDL does here, from first to last, is on this
    // thread; the pad is used only between its opening and its closing.
    unsafe {
        (sdl.set_main_ready)();
        if !(sdl.init)(SDL_INIT_GAMEPAD) {
            return;
        }
        let mut open: Option<*mut c_void> = None;
        let mut look = Instant::now();
        let mut until = None;
        loop {
            (sdl.pump)();
            // Nobody reads the events: don't let them pile up.
            (sdl.flush)(0, u32::MAX);
            if let Some(gone) = open.take_if(|pad| !(sdl.connected)(*pad)) {
                (sdl.close)(gone);
                seen.store(0, Relaxed);
                until = None;
            }
            if open.is_none() && Instant::now() >= look {
                look = Instant::now() + Duration::from_millis(500);
                if let Some((id, kind)) = other(sdl) {
                    let pad = (sdl.open)(id);
                    if !pad.is_null() {
                        open = Some(pad);
                        seen.store(kind.max(0) as u32 + 1, Relaxed);
                    }
                }
            }
            let now = open.map_or(0, |pad| {
                (0..)
                    .zip(BUTTONS)
                    .filter(|&(i, _)| (sdl.button)(pad, i))
                    .fold(0, |all, (_, bit)| all | bit)
            });
            held.store(now, Relaxed);
            if until.is_some_and(|end| Instant::now() >= end) {
                until = None;
                if let Some(pad) = open {
                    (sdl.rumble)(pad, 0, 0, 0);
                }
            }
            match asked.recv_timeout(Duration::from_millis(20)) {
                Ok((speed, tell)) => {
                    // A little longer than the test, which ends it.
                    let length = TEST.as_millis() as u32 + 200;
                    let took = open.is_some_and(|pad| (sdl.rumble)(pad, speed, speed, length));
                    until = took.then(|| Instant::now() + TEST);
                    let _ = tell.send(took);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        if let Some(pad) = open {
            (sdl.rumble)(pad, 0, 0, 0);
            (sdl.close)(pad);
        }
        (sdl.quit)();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_the_library_there_is_no_pad_and_nothing_waits() {
        let started = Instant::now();
        let motors = Motors::start(Path::new("C:\\not here\\SDL3.dll"));
        assert!(!motors.test(1000));
        assert_eq!((motors.pad(), motors.buttons()), (None, 0));
        drop(motors);
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    /// With the real library: it starts, looks and ends, twice. Says which
    /// pad it saw; shakes nothing.
    #[test]
    #[ignore = "needs TOCA_SDL3, the path of SDL3.dll"]
    fn the_real_library_starts_and_ends() {
        let dll = std::env::var_os("TOCA_SDL3").expect("TOCA_SDL3");
        for _ in 0..2 {
            let motors = Motors::start(Path::new(&dll));
            std::thread::sleep(Duration::from_millis(1500));
            println!("seen: {:?}, at rest: {}", motors.pad(), motors.test(0));
        }
    }
}
