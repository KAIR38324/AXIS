use crate::{Fault, storage};
use std::{
    fs::File,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::Arc,
};
use windows_sys::Win32::{
    Foundation::WAIT_OBJECT_0,
    Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle},
    System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject},
};

// Signal only, no command or caller-controlled payload crosses processes.
// A second launch can signal before the first window has finished loading.
#[derive(Clone)]
pub struct Activation(Arc<OwnedHandle>);

impl Activation {
    pub(crate) fn new(file: &File) -> Result<Self, Fault> {
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: the file and the writable information buffer outlive the synchronous call.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(storage());
        }
        let name: Vec<u16> = format!(
            "Local\\AXIS-{:08x}-{:08x}{:08x}\0",
            info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
        )
        .encode_utf16()
        .collect();
        // SAFETY: Windows receives a terminated name and returns an owned event handle.
        let raw = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
        if raw.is_null() {
            return Err(storage());
        }
        // SAFETY: only this owner closes the handle returned by CreateEventW.
        Ok(Self(Arc::new(unsafe { OwnedHandle::from_raw_handle(raw) })))
    }

    pub(crate) fn signal(&self) -> Result<(), Fault> {
        // SAFETY: the borrowed event stays live for this call.
        if unsafe { SetEvent(self.0.as_raw_handle()) } == 0 {
            Err(storage())
        } else {
            Ok(())
        }
    }

    pub fn wait(&self) -> bool {
        // SAFETY: self owns a reference to the event for the entire wait.
        unsafe { WaitForSingleObject(self.0.as_raw_handle(), INFINITE) == WAIT_OBJECT_0 }
    }
}
