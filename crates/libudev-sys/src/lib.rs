//! libudev for `gilrs`, which reads the controllers: the functions it calls, under the names of
//! the crate `libudev-sys` it asks for, which this stands in for.
//!
//! That one binds the library when the program is linked. Building it then takes libudev's
//! headers, and a computer without the library could not even start the game. Here it is opened
//! the first time it is wanted. Where it is not to be had `udev_new` has no answer (a null, as
//! the library itself gives when it fails), and `gilrs` finds no controllers.
#![cfg(any(target_os = "linux", target_os = "dragonfly", target_os = "freebsd"))]
#![allow(non_camel_case_types)]
// What each function wants is in libudev's own manual.
#![allow(clippy::missing_safety_doc)]

use libc::{c_char, c_int, c_void};
use std::sync::OnceLock;

macro_rules! things {
    ($($name:ident)*) => {$(
        #[repr(C)]
        pub struct $name {
            _private: [u8; 0],
        }
    )*};
}

things!(udev udev_list_entry udev_device udev_monitor udev_enumerate);

/// The library as systems that have it name it; the name without a number is for those who
/// build programs.
const NAMES: [&std::ffi::CStr; 2] = [c"libudev.so.1", c"libudev.so.0"];

macro_rules! functions {
    ($(fn $name:ident($($arg:ident: $of:ty),*) $(-> $gives:ty)?;)*) => {
        /// Where each of them is.
        struct Library {
            $($name: unsafe extern "C" fn($($of),*) $(-> $gives)?,)*
        }

        impl Library {
            /// All of them, or none.
            fn open() -> Option<Library> {
                // SAFETY: the name is a C string; the library's own start does nothing.
                let open = |n: &&std::ffi::CStr| unsafe {
                    libc::dlopen(n.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL)
                };
                let library = NAMES.iter().map(open).find(|l| !l.is_null())?;
                $(
                    let name = concat!(stringify!($name), "\0");
                    // SAFETY: the library is open and stays so, and the name ends with a zero.
                    let $name = unsafe { libc::dlsym(library, name.as_ptr().cast()) };
                    if $name.is_null() {
                        return None;
                    }
                )*
                Some(Library {
                    // SAFETY: this is what libudev.h says each of them is.
                    $($name: unsafe {
                        std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($of),*) $(-> $gives)?>($name)
                    },)*
                })
            }
        }

        $(
            pub unsafe fn $name($($arg: $of),*) $(-> $gives)? {
                match library() {
                    Some(l) => unsafe { (l.$name)($($arg),*) },
                    // SAFETY: a null, a 0 or nothing.
                    None => unsafe { std::mem::zeroed() },
                }
            }
        )*
    };
}

fn library() -> Option<&'static Library> {
    static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
    LIBRARY.get_or_init(Library::open).as_ref()
}

functions! {
    fn udev_new() -> *mut udev;
    fn udev_ref(udev: *mut udev) -> *mut udev;
    fn udev_unref(udev: *mut udev) -> *mut udev;

    fn udev_list_entry_get_next(entry: *mut udev_list_entry) -> *mut udev_list_entry;
    fn udev_list_entry_get_name(entry: *mut udev_list_entry) -> *const c_char;
    fn udev_list_entry_get_value(entry: *mut udev_list_entry) -> *const c_char;

    fn udev_device_new_from_syspath(udev: *mut udev, path: *const c_char) -> *mut udev_device;
    fn udev_device_ref(device: *mut udev_device) -> *mut udev_device;
    fn udev_device_unref(device: *mut udev_device) -> *mut udev_device;
    fn udev_device_get_syspath(device: *mut udev_device) -> *const c_char;
    fn udev_device_get_devnode(device: *mut udev_device) -> *const c_char;
    fn udev_device_get_action(device: *mut udev_device) -> *const c_char;
    fn udev_device_get_property_value(device: *mut udev_device, key: *const c_char) -> *const c_char;
    fn udev_device_get_properties_list_entry(device: *mut udev_device) -> *mut udev_list_entry;

    fn udev_monitor_new_from_netlink(udev: *mut udev, name: *const c_char) -> *mut udev_monitor;
    fn udev_monitor_unref(monitor: *mut udev_monitor) -> *mut udev_monitor;
    fn udev_monitor_enable_receiving(monitor: *mut udev_monitor) -> c_int;
    fn udev_monitor_get_fd(monitor: *mut udev_monitor) -> c_int;
    fn udev_monitor_receive_device(monitor: *mut udev_monitor) -> *mut udev_device;
    fn udev_monitor_filter_add_match_subsystem_devtype(monitor: *mut udev_monitor, subsystem: *const c_char, devtype: *const c_char) -> c_int;

    fn udev_enumerate_new(udev: *mut udev) -> *mut udev_enumerate;
    fn udev_enumerate_unref(list: *mut udev_enumerate) -> *mut udev_enumerate;
    fn udev_enumerate_add_match_subsystem(list: *mut udev_enumerate, subsystem: *const c_char) -> c_int;
    fn udev_enumerate_add_match_property(list: *mut udev_enumerate, key: *const c_char, value: *const c_char) -> c_int;
    fn udev_enumerate_scan_devices(list: *mut udev_enumerate) -> c_int;
    fn udev_enumerate_get_list_entry(list: *mut udev_enumerate) -> *mut udev_list_entry;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the library there it lists what it is asked for; without, nothing is wrong either.
    #[test]
    fn the_library_answers_or_there_is_none() {
        // SAFETY: each is given what the one before gave.
        unsafe {
            let udev = udev_new();
            assert_eq!(udev.is_null(), library().is_none());
            if udev.is_null() {
                return;
            }
            let list = udev_enumerate_new(udev);
            assert!(!list.is_null());
            // (A subsystem every Linux has.)
            assert!(udev_enumerate_add_match_subsystem(list, c"mem".as_ptr()) >= 0);
            assert!(udev_enumerate_scan_devices(list) >= 0);
            let mut entry = udev_enumerate_get_list_entry(list);
            while !entry.is_null() {
                let name = std::ffi::CStr::from_ptr(udev_list_entry_get_name(entry));
                assert!(name.to_string_lossy().starts_with("/sys/"));
                entry = udev_list_entry_get_next(entry);
            }
            udev_enumerate_unref(list);
            udev_unref(udev);
        }
    }
}
