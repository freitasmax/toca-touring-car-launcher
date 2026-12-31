//! The Win32 calls the SDK doesn't make: Windows' language, the dialog
//! that opens a file, the desktop and its shortcuts.

use std::ffi::c_void;
use std::io;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use rea_launcher_win32::wide::{from_wide, wide};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR,
    OPENFILENAMEW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows_sys::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Programs, SHCNE_ASSOCCHANGED, SHCNF_FLUSH, SHChangeNotify,
    SHGetKnownFolderPath,
};
use windows_sys::core::GUID;

/// Tells RivaTuner Statistics Server (MSI Afterburner's overlay) to leave
/// this program's window alone: it is drawn with OpenGL, as a game is. The
/// name and the zero are RivaTuner's own convention (its ReadMe, 7.3.0), and
/// `build.rs` exports it. The game is another program and keeps the overlay.
#[used]
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static RTSSHooksCompatibility: u32 = 0;

/// The LANGID Windows' own menus are in.
pub fn ui_language() -> u16 {
    // SAFETY: a plain query.
    unsafe { GetUserDefaultUILanguage() }
}

/// Makes Windows read the programs' icons again: the desktop goes on showing
/// the ones it knew when a program is replaced.
pub fn refresh_icons() {
    // SAFETY: this event takes no items.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_FLUSH, null(), null()) };
}

/// Asks for a file. Each filter is a name and its patterns ("*.iso;*.bin").
pub fn pick_file(title: &str, filters: &[(&str, &str)]) -> Option<PathBuf> {
    let title = wide(title);
    let list: String = filters.iter().fold(String::new(), |list, (name, files)| {
        list + name + "\0" + files + "\0"
    });
    let list = wide(list);
    let mut file = vec![0u16; 0x8000];
    // SAFETY: a zeroed structure is a valid empty one; its strings and
    // buffer outlive the modal call.
    unsafe {
        let mut dialog: OPENFILENAMEW = std::mem::zeroed();
        dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        dialog.hwndOwner = GetActiveWindow();
        dialog.lpstrFilter = list.as_ptr();
        dialog.lpstrFile = file.as_mut_ptr();
        dialog.nMaxFile = file.len() as u32;
        dialog.lpstrTitle = title.as_ptr();
        dialog.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;
        (GetOpenFileNameW(&mut dialog) != 0).then(|| from_wide(&file).into())
    }
}

/// The desktop's folder, wherever OneDrive or the player moved it.
pub fn desktop() -> Option<PathBuf> {
    known_folder(&FOLDERID_Desktop)
}

/// The player's own programs in the Start menu.
pub fn start_menu() -> Option<PathBuf> {
    known_folder(&FOLDERID_Programs)
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    let mut path = null_mut();
    // SAFETY: the shell's string is copied, then freed, in either case.
    unsafe {
        let ok = SHGetKnownFolderPath(id, 0, null_mut(), &mut path) >= 0;
        let text = (ok && !path.is_null()).then(|| {
            let len = (0..).take_while(|&i| *path.add(i) != 0).count();
            from_wide(std::slice::from_raw_parts(path, len)).into()
        });
        CoTaskMemFree(path.cast());
        text
    }
}

#[repr(C)]
struct IUnknownTable {
    query: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
    add: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

/// `IShellLinkW`, down to the calls made here.
#[repr(C)]
struct ShellLinkTable {
    base: IUnknownTable,
    get_path: unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut c_void, u32) -> i32,
    _ids: [usize; 2],
    _get_description: usize,
    set_description: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
    _get_directory: usize,
    set_directory: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
    _arguments_to_resolve: [usize; 10],
    set_path: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
}

/// `IPersistFile`.
#[repr(C)]
struct PersistFileTable {
    base: IUnknownTable,
    _class: usize,
    _dirty: usize,
    load: unsafe extern "system" fn(*mut c_void, *const u16, u32) -> i32,
    save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32,
}

const CLSID_SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
const IID_SHELL_LINK: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
const IID_PERSIST_FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);

/// A COM object, let go of when dropped.
struct Object(*mut c_void);

impl Object {
    /// # Safety
    /// `T` is the table of the interface this object was asked for.
    unsafe fn table<T>(&self) -> &T {
        // SAFETY: a COM object starts with the pointer to its table.
        unsafe { &**self.0.cast::<*const T>() }
    }
}

impl Drop for Object {
    fn drop(&mut self) {
        // SAFETY: every interface's table starts with IUnknown's.
        unsafe { (self.table::<IUnknownTable>().release)(self.0) };
    }
}

/// Runs `act` with a shell link and the same link as a file.
fn with_link<T>(act: impl FnOnce(&Object, &Object) -> Result<T, i32>) -> Result<T, i32> {
    let check = |code: i32| if code < 0 { Err(code) } else { Ok(()) };
    // SAFETY: COM is let go of only when this call took it (S_OK or
    // S_FALSE), after both objects.
    unsafe {
        let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let result = (|| {
            let mut link = null_mut();
            check(CoCreateInstance(
                &CLSID_SHELL_LINK,
                null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_SHELL_LINK,
                &mut link,
            ))?;
            let link = Object(link);
            let mut file = null_mut();
            let query = link.table::<IUnknownTable>().query;
            check(query(link.0, &IID_PERSIST_FILE, &mut file))?;
            act(&link, &Object(file))
        })();
        if com >= 0 {
            CoUninitialize();
        }
        result
    }
}

/// Writes the shortcut `at` to `program`, started in its own folder.
pub fn write_shortcut(at: &Path, program: &Path, description: &str) -> io::Result<()> {
    let folder = program.parent().unwrap_or(program);
    with_link(|link, file| {
        // SAFETY: the tables of the two interfaces asked for, and
        // NUL-terminated strings that outlive the calls.
        unsafe {
            let (link_table, file_table) = (
                link.table::<ShellLinkTable>(),
                file.table::<PersistFileTable>(),
            );
            for code in [
                (link_table.set_path)(link.0, wide(program).as_ptr()),
                (link_table.set_directory)(link.0, wide(folder).as_ptr()),
                (link_table.set_description)(link.0, wide(description).as_ptr()),
                (file_table.save)(file.0, wide(at).as_ptr(), 1),
            ] {
                if code < 0 {
                    return Err(code);
                }
            }
        }
        Ok(())
    })
    .map_err(io::Error::from_raw_os_error)
}

/// The program the shortcut `at` starts.
pub fn shortcut_target(at: &Path) -> Option<PathBuf> {
    with_link(|link, file| {
        let mut path = [0u16; 1024];
        const RAW_PATH: u32 = 4;
        // SAFETY: as in `write_shortcut`; the buffer's own length is given.
        unsafe {
            let load = file.table::<PersistFileTable>().load;
            let get_path = link.table::<ShellLinkTable>().get_path;
            let mut code = load(file.0, wide(at).as_ptr(), 0);
            if code >= 0 {
                let len = path.len() as i32;
                code = get_path(link.0, path.as_mut_ptr(), len, null_mut(), RAW_PATH);
            }
            if code < 0 {
                return Err(code);
            }
        }
        Ok(PathBuf::from(from_wide(&path)))
    })
    .ok()
    .filter(|path| !path.as_os_str().is_empty())
}
