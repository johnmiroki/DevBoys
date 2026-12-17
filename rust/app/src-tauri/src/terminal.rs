use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_DISK, FILE_TYPE_PIPE, GetFileType};
use windows_sys::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    SetStdHandle,
};

/// Connects this process to the terminal it was started from. Windows does not do that for a program built for the
/// windows subsystem, so its output would be lost. Streams redirected to a file or a pipe stay redirected.
pub fn attach_to_parent() {
    // SAFETY: these functions take no pointers and accept any handle value, including null and invalid ones.
    unsafe {
        let redirected = [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE]
            .map(|stream| (stream, GetStdHandle(stream)))
            .into_iter()
            .filter(|&(_, handle)| matches!(GetFileType(handle), FILE_TYPE_DISK | FILE_TYPE_PIPE))
            .collect::<Vec<_>>();
        // Fails when the parent has no terminal, for example when an MCP client started it: nothing to connect then.
        AttachConsole(ATTACH_PARENT_PROCESS);
        for (stream, handle) in redirected {
            SetStdHandle(stream, handle);
        }
    }
}
