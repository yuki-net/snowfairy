use super::*;

pub(super) unsafe fn take_output(
    table: &ExtensionApiV1,
    output: OwnedBytes,
) -> Result<String, String> {
    let result = if output.len > MAX_MESSAGE_BYTES || (output.len == 0) != output.ptr.is_null() {
        Err("invalid native extension output".into())
    } else {
        let bytes = if output.len == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(output.ptr, output.len) }
        };
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| "invalid native extension UTF-8".into())
    };
    unsafe { table.release.unwrap()(output) };
    result
}

pub(super) unsafe fn view(value: ByteView) -> Result<Vec<u8>, String> {
    if value.len > MAX_MESSAGE_BYTES || (value.len == 0) != value.ptr.is_null() {
        return Err("invalid native Host request".into());
    }
    Ok(if value.len == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(value.ptr, value.len) }.to_vec()
    })
}

pub(super) unsafe extern "C" fn host_call(
    context: *mut c_void,
    method: ByteView,
    payload: ByteView,
    output: *mut OwnedBytes,
) -> i32 {
    if context.is_null() || output.is_null() {
        return STATUS_ERROR;
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let state = unsafe { &*context.cast::<HostState>() };
        if state.thread != thread::current().id() {
            return Err("native Host calls must use the calling thread".to_owned());
        }
        let method =
            String::from_utf8(unsafe { view(method)? }).map_err(|_| "invalid method UTF-8")?;
        if method.is_empty() || method.len() > 256 {
            return Err("invalid method".to_owned());
        }
        let payload = serde_json::from_slice(&unsafe { view(payload)? })
            .map_err(|_| "invalid Host request JSON")?;
        let invocation = state
            .invocation
            .lock()
            .map_err(|_| "native invocation state unavailable")?
            .clone();
        let response = (state.broker)(&method, payload, invocation.as_ref())?;
        serde_json::to_vec(&response).map_err(|error| error.to_string())
    }));
    let (status, bytes) = match result {
        Ok(Ok(bytes)) if bytes.len() <= MAX_MESSAGE_BYTES => (STATUS_OK, bytes),
        Ok(Ok(_)) => (STATUS_ERROR, b"Host response too large".to_vec()),
        Ok(Err(error)) => (STATUS_ERROR, error.into_bytes()),
        Err(_) => (STATUS_ERROR, b"Host capability failed".to_vec()),
    };
    let bytes = if bytes.len() > MAX_MESSAGE_BYTES {
        b"Host error too large".to_vec()
    } else {
        bytes
    };
    let mut bytes = bytes.into_boxed_slice();
    let result = if bytes.is_empty() {
        OwnedBytes::EMPTY
    } else {
        let result = OwnedBytes {
            ptr: bytes.as_mut_ptr(),
            len: bytes.len(),
        };
        std::mem::forget(bytes);
        result
    };
    unsafe {
        *output = result;
    }
    status
}

pub(super) unsafe extern "C" fn host_release(_: *mut c_void, value: OwnedBytes) {
    if !value.ptr.is_null() && value.len != 0 {
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(value.ptr, value.len)) });
    }
}
