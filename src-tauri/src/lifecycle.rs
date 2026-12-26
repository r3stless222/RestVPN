//! Windows owns the lifetime of the core. A second, windowless copy of
//! RestVPN watches a pipe only while the Windows proxy is installed. It can
//! recover the snapshot even if the UI process is terminated without unwinding.
use std::{
    env,
    io::{self, Read, Write},
    mem::size_of,
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    process::{Child, Command, Stdio},
    ptr,
};
use windows_sys::{
    w,
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, HANDLE},
        System::{
            Console::{
                SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_CLOSE_EVENT, CTRL_C_EVENT,
                CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
            },
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
                OpenJobObjectW, SetInformationJobObject, TerminateJobObject,
                JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            },
            SystemServices::JOB_OBJECT_TERMINATE,
            Threading::{ExitProcess, CREATE_NO_WINDOW},
        },
    },
};

const JOB: *const u16 = w!(r"Local\app.restvpn.desktop.sing-box");
const PROXY_GUARD: &str = "--restvpn-proxy-guard";

fn owned(handle: HANDLE) -> io::Result<OwnedHandle> {
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: CreateJobObjectW and OpenJobObjectW return a new owned handle.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// Only after acquiring the single-instance lock. Never enumerate or kill
/// processes by executable name: unrelated VPN clients also use sing-box.
pub fn reap_orphans() -> io::Result<()> {
    // SAFETY: JOB is a static, null-terminated name local to this logon.
    let job = match owned(unsafe { OpenJobObjectW(JOB_OBJECT_TERMINATE, 0, JOB) }) {
        Err(e) if e.raw_os_error() == Some(ERROR_FILE_NOT_FOUND as i32) => return Ok(()),
        result => result?,
    };
    // SAFETY: the handle is held for the duration of the call.
    if unsafe { TerminateJobObject(job.as_raw_handle(), 1) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Assign before supplying stdin. An unassigned child cannot start a tunnel.
pub fn supervise(child: &tokio::process::Child) -> io::Result<OwnedHandle> {
    let process = child.raw_handle().ok_or(io::ErrorKind::BrokenPipe)?;
    // Tests have isolated, unnamed jobs and never touch a running client.
    let name = if cfg!(test) { ptr::null() } else { JOB };
    // SAFETY: default security and a null or static UTF-16 name. The parent
    // owns the only job handle, which cannot be inherited by its children.
    let job = owned(unsafe { CreateJobObjectW(ptr::null(), name) })?;
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: limits lives through the call, both handles are borrowed.
    unsafe {
        if SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            ptr::addr_of!(limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) == 0
            || AssignProcessToJobObject(job.as_raw_handle(), process) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(job)
}

pub struct ProxyRecovery(Child);

impl ProxyRecovery {
    pub fn spawn() -> io::Result<Self> {
        Command::new(env::current_exe()?)
            .arg(PROXY_GUARD)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(Self)
    }

    pub fn disarm(&mut self) {
        // A byte means the snapshot has already been restored. EOF without
        // a byte means the parent disappeared or its restore attempt failed.
        if let Some(mut pipe) = self.0.stdin.take() {
            let _ = pipe.write_all(&[1]);
        }
    }
}

pub fn run_helper() -> bool {
    if !env::args_os().nth(1).is_some_and(|arg| arg == PROXY_GUARD) {
        return false;
    }
    if io::stdin().read_exact(&mut [0]).is_err() {
        // A new RestVPN instance can win the handoff and recover on startup.
        // Never undo a connection established by the replacement instance.
        if let Ok(Some(_guard)) = crate::instance::recovery_lock() {
            let _ = reap_orphans();
            let _ = crate::system_proxy::recover_proxy(crate::core_manager::PROXY_PORT);
        }
    }
    true
}

unsafe extern "system" fn console_event(signal: u32) -> i32 {
    match signal {
        CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT
        | CTRL_SHUTDOWN_EVENT => {
            // SAFETY: Windows closes the job and pipe even without destructors.
            // Avoid waiting on a GUI or Tokio lock on this control thread.
            unsafe { ExitProcess(1) }
        }
        _ => 0,
    }
}

pub fn install_handlers() {
    // SAFETY: the callback lives until process termination. A GUI-only process
    // may not have a console. Job and pipe cleanup also cover that case.
    unsafe {
        SetConsoleCtrlHandler(Some(console_event), 1);
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        // A panic can happen under the session mutex, even inside a Tokio task.
        // Closing the handles is independent of the runtime and panic location.
        std::process::exit(1);
    }));
}
