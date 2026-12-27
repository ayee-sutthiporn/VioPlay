//! Media for libVLC. An encrypted film is read through callbacks that decrypt it on the way, so no plain copy is made.

use libloading::Library;
use std::{
    ffi::{c_char, c_int, c_void, CString},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use vioplay_core::{secret, vault::{Meta, Reader}};

type P = *mut c_void;
type Open = unsafe extern "C" fn(P, *mut P, *mut u64) -> c_int;
type ReadBytes = unsafe extern "C" fn(P, *mut u8, usize) -> isize;
type SeekTo = unsafe extern "C" fn(P, u64) -> c_int;
type Close = unsafe extern "C" fn(P);
type NewCallbacks = unsafe extern "C" fn(P, Open, ReadBytes, SeekTo, Close, P) -> P;
type NewPath = unsafe extern "C" fn(P, *const c_char) -> P;

/// What the callbacks open. It has to live as long as the media made from it.
pub(crate) struct Source {
    path: PathBuf,
    meta: Meta,
}

unsafe extern "C" fn open(opaque: P, data: *mut P, size: *mut u64) -> c_int {
    let source = &*(opaque as *const Source);
    let Ok(reader) = Reader::open(&source.path, source.meta.clone()) else { return -1 };
    *size = reader.length();
    *data = Box::into_raw(Box::new(reader)) as P;
    0
}

unsafe extern "C" fn read(data: P, buffer: *mut u8, length: usize) -> isize {
    let reader = &mut *(data as *mut Reader);
    reader.read(std::slice::from_raw_parts_mut(buffer, length)).map_or(-1, |n| n as isize)
}

unsafe extern "C" fn seek(data: P, to: u64) -> c_int {
    let reader = &mut *(data as *mut Reader);
    if reader.seek(SeekFrom::Start(to)).is_ok() { 0 } else { -1 }
}

unsafe extern "C" fn close(data: P) {
    drop(Box::from_raw(data as *mut Reader));
}

/// The media for a file (null when it cannot be made) and, for an encrypted one, what must be kept with it.
pub(crate) unsafe fn media(library: &Library, instance: P, path: &Path) -> (P, Option<Box<Source>>) {
    let Some(meta) = secret::meta(path) else {
        let Ok(new) = library.get::<NewPath>(b"libvlc_media_new_path\0") else { return (std::ptr::null_mut(), None) };
        // libVLC on Windows does not open a path written with `/`
        let name = CString::new(path.to_string_lossy().replace('/', "\\")).unwrap_or_default();
        return (new(instance, name.as_ptr()), None);
    };
    let Ok(new) = library.get::<NewCallbacks>(b"libvlc_media_new_callbacks\0") else { return (std::ptr::null_mut(), None) };
    let source = Box::new(Source { path: path.to_path_buf(), meta });
    let media = new(instance, open, read, seek, close, &*source as *const Source as P);
    (media, Some(source))
}
