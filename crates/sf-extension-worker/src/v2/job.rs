//! Windows Job Object で v2 拡張の子孫をまとめる。
//!
//! 拡張は Host から見て 1 つの子プロセスだが、その配下に任意個の子孫を作る。
//! `Child::kill` は直接の子だけを終了するため、孫が残ると Host の終了後も
//! port や作業 directory を占有し続ける。Job に `KILL_ON_JOB_CLOSE` を立てて
//! おくと、job handle を閉じた時点で job に属する全プロセスが OS に終了される。
//!
//! job への割り当ては spawn 直後に行う。割り当て前に拡張が子孫を作った場合、
//! その子孫は job の外に出る。この窓を閉じるには作成を停止状態にする必要が
//! あるが、`std::process::Command` は再開 API を公開しない。

use std::{io, mem, ptr};

use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::{
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
            SetInformationJobObject,
        },
        Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE},
    },
};

/// 1 つの job にまとめた子プロセス群。Drop で handle を閉じ、所属する全プロセスを終了する。
pub struct ProcessJob(HANDLE);

// handle はカーネルオブジェクトへの参照で、どのスレッドから閉じても同じ意味を持つ。
// `HANDLE` の型自体が Send でないため明示する（`crates/sf-host-platform/src/process` の同じ扱いに合わせる）。
unsafe impl Send for ProcessJob {}

impl ProcessJob {
    /// 空の job を作り、閉じたときに配下を終了するよう設定する。
    pub fn new() -> io::Result<Self> {
        let handle = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = Self(handle);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                mem::size_of_val(&info) as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }

    /// `pid` のプロセスを job に移す。Host 自身が job に属し入れ子を許さない環境では
    /// 失敗するため、呼び出し側は失敗時に直接の子だけを終了する経路へ落ちる。
    pub fn assign(&self, pid: u32) -> io::Result<()> {
        let process = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid) };
        if process.is_null() {
            return Err(io::Error::last_os_error());
        }
        let assigned = unsafe { AssignProcessToJobObject(self.0, process) };
        let error = io::Error::last_os_error();
        unsafe { CloseHandle(process) };
        if assigned == 0 {
            return Err(error);
        }
        Ok(())
    }
}

impl Drop for ProcessJob {
    fn drop(&mut self) {
        // handle を閉じると KILL_ON_JOB_CLOSE により配下が終了する。
        unsafe { CloseHandle(self.0) };
    }
}
