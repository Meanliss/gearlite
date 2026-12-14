//! Pure-Rust native Win32 HID implementation (zero C dependencies, zero DLLs).
//! Uses SetupAPI + hid.dll + Overlapped File I/O directly via windows-sys.

use std::ptr;

use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetFeature, HidD_GetHidGuid,
    HidD_GetManufacturerString, HidD_GetPreparsedData, HidD_GetProductString, HidD_SetFeature,
    HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS, HIDP_STATUS_SUCCESS,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE,
    INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};

#[derive(Clone, Debug)]
pub struct HidDeviceInfo {
    pub path: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub input_report_len: usize,
    pub output_report_len: usize,
    pub feature_report_len: usize,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
}

impl HidDeviceInfo {
    pub fn vendor_id(&self) -> u16 {
        self.vendor_id
    }
    pub fn product_id(&self) -> u16 {
        self.product_id
    }
    pub fn usage_page(&self) -> u16 {
        self.usage_page
    }
    pub fn usage(&self) -> u16 {
        self.usage
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn product_string(&self) -> Option<&str> {
        self.product.as_deref()
    }
    pub fn manufacturer_string(&self) -> Option<&str> {
        self.manufacturer.as_deref()
    }
}

pub struct HidApi {
    devices: Vec<HidDeviceInfo>,
}

impl HidApi {
    pub fn new() -> Result<Self, String> {
        let mut api = Self {
            devices: Vec::new(),
        };
        api.refresh_devices()?;
        Ok(api)
    }

    pub fn refresh_devices(&mut self) -> Result<(), String> {
        self.devices.clear();
        unsafe {
            let mut hid_guid: GUID = std::mem::zeroed();
            HidD_GetHidGuid(&mut hid_guid);

            let dev_info = SetupDiGetClassDevsW(
                &hid_guid,
                ptr::null(),
                ptr::null_mut(),
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            );
            if dev_info == -1isize {
                return Err("SetupDiGetClassDevsW failed".into());
            }

            let mut index = 0u32;
            let mut detail_buf: Vec<u32> = Vec::new();
            let detail_header_size = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            let path_offset = std::mem::offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath);
            loop {
                let mut iface_data: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
                iface_data.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
                if SetupDiEnumDeviceInterfaces(
                    dev_info,
                    ptr::null(),
                    &hid_guid,
                    index,
                    &mut iface_data,
                ) == 0
                {
                    break;
                }
                index += 1;

                let mut req_size = 0u32;
                SetupDiGetDeviceInterfaceDetailW(
                    dev_info,
                    &iface_data,
                    ptr::null_mut(),
                    0,
                    &mut req_size,
                    ptr::null_mut(),
                );
                if (req_size as usize) < detail_header_size {
                    continue;
                }

                // Allocate u32-backed buffer so alignment >= 4 is guaranteed for SP_DEVICE_INTERFACE_DETAIL_DATA_W.
                let words = (req_size as usize).div_ceil(4) + 1;
                detail_buf.clear();
                detail_buf.resize(words, 0);
                let detail = detail_buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
                (*detail).cbSize = detail_header_size as u32;

                if SetupDiGetDeviceInterfaceDetailW(
                    dev_info,
                    &iface_data,
                    detail,
                    req_size,
                    ptr::null_mut(),
                    ptr::null_mut(),
                ) == 0
                {
                    continue;
                }

                // Extract null-terminated UTF-16 path bounded by req_size.
                let path_ptr = ptr::addr_of!((*detail).DevicePath) as *const u16;
                let max_u16 = (req_size as usize).saturating_sub(path_offset) / 2;
                let mut len = 0usize;
                while len < max_u16 && *path_ptr.add(len) != 0 {
                    len += 1;
                }
                let wide_slice = std::slice::from_raw_parts(path_ptr, len);
                let path = String::from_utf16_lossy(wide_slice);

                // Open with access=0 to query attributes/caps without blocking exclusive mice/keyboards.
                // `detail_buf` has a trailing zero u32 so `path_ptr` is guaranteed NUL-terminated.
                let handle = CreateFileW(
                    path_ptr,
                    0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    ptr::null(),
                    OPEN_EXISTING,
                    0,
                    ptr::null_mut(),
                );
                if handle == INVALID_HANDLE_VALUE {
                    continue;
                }

                let mut attrs: HIDD_ATTRIBUTES = std::mem::zeroed();
                attrs.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
                let got_attrs = HidD_GetAttributes(handle, &mut attrs) != 0;

                let mut usage_page = 0u16;
                let mut usage = 0u16;
                let mut input_len = 0usize;
                let mut output_len = 0usize;
                let mut feature_len = 0usize;

                let mut preparsed = 0isize;
                if HidD_GetPreparsedData(handle, &mut preparsed) != 0 {
                    let mut caps: HIDP_CAPS = std::mem::zeroed();
                    if HidP_GetCaps(preparsed, &mut caps) == HIDP_STATUS_SUCCESS {
                        usage_page = caps.UsagePage;
                        usage = caps.Usage;
                        input_len = caps.InputReportByteLength as usize;
                        output_len = caps.OutputReportByteLength as usize;
                        feature_len = caps.FeatureReportByteLength as usize;
                    }
                    HidD_FreePreparsedData(preparsed);
                }

                // Skip slow USB string descriptor queries on standard non-vendor HID collections
                // (all supported VGN / QMK VIA / Sparklink interfaces live on usage pages >= 0xFF00).
                let (manufacturer, product) = if got_attrs && usage_page >= 0xFF00 {
                    (
                        query_hid_string(handle, HidD_GetManufacturerString),
                        query_hid_string(handle, HidD_GetProductString),
                    )
                } else {
                    (None, None)
                };

                CloseHandle(handle);

                if got_attrs {
                    self.devices.push(HidDeviceInfo {
                        path,
                        vendor_id: attrs.VendorID,
                        product_id: attrs.ProductID,
                        usage_page,
                        usage,
                        input_report_len: input_len,
                        output_report_len: output_len,
                        feature_report_len: feature_len,
                        manufacturer,
                        product,
                    });
                }
            }

            SetupDiDestroyDeviceInfoList(dev_info);
        }
        Ok(())
    }

    pub fn device_list(&self) -> std::slice::Iter<'_, HidDeviceInfo> {
        self.devices.iter()
    }

    pub fn open_path(&self, path: &str) -> Result<HidDevice, String> {
        let info = self.devices.iter().find(|d| d.path == path);
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let handle = CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                ptr::null_mut(),
            );
            if handle == INVALID_HANDLE_VALUE {
                let err = GetLastError();
                return Err(format!("CreateFileW failed (Win32 error {err})"));
            }

            let mut input_len = info.map(|i| i.input_report_len).unwrap_or(65);
            let mut output_len = info.map(|i| i.output_report_len).unwrap_or(65);
            let mut feature_len = info.map(|i| i.feature_report_len).unwrap_or(65);
            if input_len == 0 || output_len == 0 || feature_len == 0 {
                let mut preparsed = 0isize;
                if HidD_GetPreparsedData(handle, &mut preparsed) != 0 {
                    let mut caps: HIDP_CAPS = std::mem::zeroed();
                    if HidP_GetCaps(preparsed, &mut caps) == HIDP_STATUS_SUCCESS {
                        if input_len == 0 {
                            input_len = caps.InputReportByteLength as usize;
                        }
                        if output_len == 0 {
                            output_len = caps.OutputReportByteLength as usize;
                        }
                        if feature_len == 0 {
                            feature_len = caps.FeatureReportByteLength as usize;
                        }
                    }
                    HidD_FreePreparsedData(preparsed);
                }
            }

            let read_event = CreateEventW(ptr::null(), 1, 0, ptr::null());
            let write_event = CreateEventW(ptr::null(), 1, 0, ptr::null());
            if read_event.is_null() || write_event.is_null() {
                let err = GetLastError();
                if !read_event.is_null() {
                    CloseHandle(read_event);
                }
                if !write_event.is_null() {
                    CloseHandle(write_event);
                }
                CloseHandle(handle);
                return Err(format!("CreateEventW failed (Win32 error {err})"));
            }

            Ok(HidDevice {
                handle,
                read_event,
                write_event,
                input_report_len: input_len.max(17),
                output_report_len: output_len.max(17),
                feature_report_len: feature_len,
            })
        }
    }
}

unsafe fn query_hid_string(
    handle: HANDLE,
    func: unsafe extern "system" fn(HANDLE, *mut core::ffi::c_void, u32) -> u8,
) -> Option<String> {
    let mut buf = [0u16; 128];
    let ok = unsafe { func(handle, buf.as_mut_ptr() as *mut core::ffi::c_void, (buf.len() * 2) as u32) };
    if ok == 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..len]).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

pub struct HidDevice {
    handle: HANDLE,
    read_event: HANDLE,
    write_event: HANDLE,
    input_report_len: usize,
    output_report_len: usize,
    feature_report_len: usize,
}

unsafe impl Send for HidDevice {}

impl Drop for HidDevice {
    fn drop(&mut self) {
        unsafe {
            if !self.read_event.is_null() {
                CloseHandle(self.read_event);
            }
            if !self.write_event.is_null() {
                CloseHandle(self.write_event);
            }
            if !self.handle.is_null() && self.handle != INVALID_HANDLE_VALUE {
                CloseHandle(self.handle);
            }
        }
    }
}

impl HidDevice {
    pub fn write(&self, data: &[u8]) -> Result<usize, String> {
        let total_len = self.output_report_len.max(data.len());
        let mut stack_buf = [0u8; 128];
        let mut heap_buf = Vec::new();
        let buf: &mut [u8] = if total_len <= stack_buf.len() {
            &mut stack_buf[..total_len]
        } else {
            heap_buf.resize(total_len, 0);
            &mut heap_buf
        };
        let copy_len = data.len().min(buf.len());
        buf[..copy_len].copy_from_slice(&data[..copy_len]);

        unsafe {
            ResetEvent(self.write_event);
            let mut ov: OVERLAPPED = std::mem::zeroed();
            ov.hEvent = self.write_event;

            let mut written = 0u32;
            let res = WriteFile(
                self.handle,
                buf.as_ptr(),
                buf.len() as u32,
                ptr::null_mut(),
                &mut ov,
            );
            if res == 0 {
                let err = GetLastError();
                if err != ERROR_IO_PENDING {
                    return Err(format!("WriteFile failed (Win32 error {err})"));
                }
                let wait = WaitForSingleObject(self.write_event, 1000);
                if wait != WAIT_OBJECT_0 {
                    CancelIoEx(self.handle, &ov);
                    let _ = GetOverlappedResult(self.handle, &ov, &mut written, 1);
                    return Err("WriteFile timeout".into());
                }
            }
            if GetOverlappedResult(self.handle, &ov, &mut written, 0) == 0 {
                return Err(format!("WriteFile GetOverlappedResult error {}", GetLastError()));
            }
            Ok(written as usize)
        }
    }

    pub fn read_timeout(&self, out: &mut [u8], timeout_ms: i32) -> Result<usize, String> {
        let report_len = self.input_report_len;
        let mut stack_raw = [0u8; 128];
        let mut heap_raw = Vec::new();
        let raw: &mut [u8] = if report_len <= stack_raw.len() {
            &mut stack_raw[..report_len]
        } else {
            heap_raw.resize(report_len, 0);
            &mut heap_raw
        };

        unsafe {
            ResetEvent(self.read_event);
            let mut ov: OVERLAPPED = std::mem::zeroed();
            ov.hEvent = self.read_event;

            let mut bytes_read = 0u32;
            let res = ReadFile(
                self.handle,
                raw.as_mut_ptr(),
                raw.len() as u32,
                ptr::null_mut(),
                &mut ov,
            );
            if res == 0 {
                let err = GetLastError();
                if err != ERROR_IO_PENDING {
                    return Err(format!("ReadFile failed (Win32 error {err})"));
                }
                let wait = WaitForSingleObject(self.read_event, timeout_ms.max(0) as u32);
                if wait == WAIT_TIMEOUT {
                    CancelIoEx(self.handle, &ov);
                    // If the IRP completed right before CancelIoEx, deliver it rather than dropping it.
                    if GetOverlappedResult(self.handle, &ov, &mut bytes_read, 1) == 0 || bytes_read == 0 {
                        return Ok(0);
                    }
                } else if wait != WAIT_OBJECT_0 {
                    CancelIoEx(self.handle, &ov);
                    let _ = GetOverlappedResult(self.handle, &ov, &mut bytes_read, 1);
                    return Err(format!("ReadFile wait failed ({wait})"));
                } else if GetOverlappedResult(self.handle, &ov, &mut bytes_read, 0) == 0 {
                    return Err(format!("ReadFile GetOverlappedResult error {}", GetLastError()));
                }
            } else if GetOverlappedResult(self.handle, &ov, &mut bytes_read, 0) == 0 {
                return Err(format!("ReadFile GetOverlappedResult error {}", GetLastError()));
            }

            let n = (bytes_read as usize).min(raw.len());
            if n == 0 {
                return Ok(0);
            }
            // Match hidapi convention: strip leading 0x00 report ID for unnumbered reports (like QMK VIA),
            // preserve non-zero report ID (like 0x08 for VGN F2 Master+).
            let slice = if raw[0] == 0x00 && n > 1 {
                &raw[1..n]
            } else {
                &raw[..n]
            };
            let copy = slice.len().min(out.len());
            out[..copy].copy_from_slice(&slice[..copy]);
            Ok(copy)
        }
    }

    /// Send a HID Feature Report (`data[0]` is the report ID, e.g. `0x00` or `0x02`).
    pub fn set_feature(&self, data: &[u8]) -> Result<(), String> {
        let total_len = self.feature_report_len.max(data.len());
        let mut stack_buf = [0u8; 128];
        let mut heap_buf = Vec::new();
        let buf: &mut [u8] = if total_len <= stack_buf.len() {
            &mut stack_buf[..total_len]
        } else {
            heap_buf.resize(total_len, 0);
            &mut heap_buf
        };
        let copy_len = data.len().min(buf.len());
        buf[..copy_len].copy_from_slice(&data[..copy_len]);

        let ok = unsafe {
            HidD_SetFeature(
                self.handle,
                buf.as_ptr() as *const core::ffi::c_void,
                buf.len() as u32,
            )
        };
        if ok == 0 {
            Err(format!("HidD_SetFeature failed (Win32 error {})", unsafe { GetLastError() }))
        } else {
            Ok(())
        }
    }

    /// Receive a HID Feature Report. `report_id` is written to byte 0 before querying;
    /// returned bytes have the leading `report_id` stripped if it matches `report_id`.
    pub fn get_feature(&self, report_id: u8, out: &mut [u8]) -> Result<usize, String> {
        let total_len = self.feature_report_len.max(out.len() + 1).max(64);
        let mut stack_buf = [0u8; 128];
        let mut heap_buf = Vec::new();
        let buf: &mut [u8] = if total_len <= stack_buf.len() {
            &mut stack_buf[..total_len]
        } else {
            heap_buf.resize(total_len, 0);
            &mut heap_buf
        };
        buf[0] = report_id;

        let ok = unsafe {
            HidD_GetFeature(
                self.handle,
                buf.as_mut_ptr() as *mut core::ffi::c_void,
                buf.len() as u32,
            )
        };
        if ok == 0 {
            return Err(format!("HidD_GetFeature failed (Win32 error {})", unsafe { GetLastError() }));
        }
        let slice = if buf[0] == report_id && buf.len() > 1 {
            &buf[1..]
        } else {
            &buf[..]
        };
        let copy = slice.len().min(out.len());
        out[..copy].copy_from_slice(&slice[..copy]);
        Ok(copy)
    }
}
