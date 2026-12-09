//! Kéo thả file qua OLE cho Kệ file: nhận file thả lên island (`IDropTarget`) và kéo file ra app khác
//! (`DoDragDrop`). Chỉ đường dẫn đi qua; không đọc nội dung file.

use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::{implement, BOOL, HRESULT};
use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HWND, POINTL, S_OK};
use windows::Win32::System::Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, IDropTarget, IDropTarget_Impl, OleInitialize, RegisterDragDrop, ReleaseStgMedium,
    RevokeDragDrop, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{DragQueryFileW, SHCreateDataObject, SHParseDisplayName, HDROP};
use windypill_core::log;

use crate::worker::post_to;

/// Clipboard format `CF_HDROP`.
const CF_HDROP: u16 = 15;

/// Đang kéo file của chính island ra ngoài: island không nhận lại file đó.
static DRAGGING_OUT: AtomicBool = AtomicBool::new(false);

fn hdrop_format() -> FORMATETC {
    FORMATETC { cfFormat: CF_HDROP, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }
}

/// Đường dẫn các file trong khối dữ liệu kéo thả (rỗng nếu không phải file).
fn paths_of(data: &IDataObject) -> Vec<String> {
    let fmt = hdrop_format();
    let Ok(mut medium) = (unsafe { data.GetData(&fmt) }) else { return Vec::new() };
    let mut out = Vec::new();
    unsafe {
        let hdrop = HDROP(medium.u.hGlobal.0);
        let count = DragQueryFileW(hdrop, u32::MAX, None);
        for i in 0..count {
            let len = DragQueryFileW(hdrop, i, None) as usize;
            let mut buf = vec![0u16; len + 1];
            let got = DragQueryFileW(hdrop, i, Some(&mut buf)) as usize;
            if got > 0 {
                out.push(String::from_utf16_lossy(&buf[..got]));
            }
        }
        ReleaseStgMedium(&mut medium);
    }
    out
}

fn has_files(data: &IDataObject) -> bool {
    let hr = unsafe { data.QueryGetData(&hdrop_format()) };
    hr == S_OK
}

#[implement(IDropTarget)]
struct DropTarget {
    hwnd: isize,
    tag: u32,
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(
        &self,
        data: windows::core::Ref<'_, IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let accept = !DRAGGING_OUT.load(Ordering::Relaxed) && data.as_ref().is_some_and(has_files);
        unsafe { *effect = if accept { DROPEFFECT_LINK } else { DROPEFFECT_NONE } };
        Ok(())
    }

    fn DragOver(&self, _keys: MODIFIERKEYS_FLAGS, _pt: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        let accept = !DRAGGING_OUT.load(Ordering::Relaxed);
        unsafe { *effect = if accept { DROPEFFECT_LINK } else { DROPEFFECT_NONE } };
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        Ok(())
    }

    fn Drop(
        &self,
        data: windows::core::Ref<'_, IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let paths = if DRAGGING_OUT.load(Ordering::Relaxed) { Vec::new() } else { data.as_ref().map(paths_of).unwrap_or_default() };
        unsafe { *effect = if paths.is_empty() { DROPEFFECT_NONE } else { DROPEFFECT_LINK } };
        if !paths.is_empty() {
            post_to(self.hwnd, self.tag, paths);
        }
        Ok(())
    }
}

/// Cho cửa sổ `hwnd` (luồng island, STA) nhận file thả vào; mỗi lần thả gửi `Vec<String>` về `tag`.
pub fn register(hwnd: HWND, tag: u32) -> bool {
    unsafe {
        if let Err(e) = OleInitialize(None) {
            log::line(&format!("file_drop_ole_init_failed {e}"));
            return false;
        }
        let target: IDropTarget = DropTarget { hwnd: hwnd.0 as isize, tag }.into();
        match RegisterDragDrop(hwnd, &target) {
            Ok(()) => true,
            Err(e) => {
                log::line(&format!("file_drop_register_failed {e}"));
                false
            }
        }
    }
}

pub fn revoke(hwnd: HWND) {
    unsafe {
        let _ = RevokeDragDrop(hwnd);
    }
}

#[implement(IDropSource)]
struct DropSource;

impl IDropSource_Impl for DropSource_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            DRAGDROP_S_CANCEL
        } else if keys.0 & MK_LBUTTON.0 == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Kéo `paths` ra khỏi island (chặn tới khi thả hoặc Esc; nút chuột trái phải đang giữ). `true` nếu app nhận file.
pub fn drag_out(paths: &[String]) -> bool {
    let mut pidls = Vec::new();
    for p in paths {
        let wide: Vec<u16> = p.encode_utf16().chain(std::iter::once(0)).collect();
        let mut pidl = std::ptr::null_mut();
        if unsafe { SHParseDisplayName(windows::core::PCWSTR(wide.as_ptr()), None, &mut pidl, 0, None) }.is_ok() && !pidl.is_null() {
            pidls.push(pidl as *const _);
        }
    }
    if pidls.is_empty() {
        return false;
    }
    let data: windows::core::Result<IDataObject> = unsafe { SHCreateDataObject(None, Some(&pidls), None) };
    for p in &pidls {
        unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(*p as *const _)) };
    }
    let Ok(data) = data else {
        log::line("file_drag_data_object_failed");
        return false;
    };
    let source: IDropSource = DropSource.into();
    let mut effect = DROPEFFECT_NONE;
    DRAGGING_OUT.store(true, Ordering::Relaxed);
    let hr = unsafe { DoDragDrop(&data, &source, DROPEFFECT_COPY | DROPEFFECT_LINK, &mut effect) };
    DRAGGING_OUT.store(false, Ordering::Relaxed);
    hr == DRAGDROP_S_DROP && effect != DROPEFFECT_NONE
}
