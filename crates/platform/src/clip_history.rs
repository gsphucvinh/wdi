//! Đọc lịch sử clipboard (Win+V) qua WinRT. Chỉ đọc khi người dùng mở bảng; không theo dõi, không lưu, không log
//! nội dung. `Clipboard` là lớp một luồng (STA): chạy trong luồng riêng và bơm thông điệp trong lúc chờ. Chặn: chỉ gọi
//! ở luồng phụ.

use std::time::{Duration, Instant};

use windows::ApplicationModel::DataTransfer::{Clipboard, ClipboardHistoryItemsResultStatus, StandardDataFormats};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PeekMessageW, MSG, PM_REMOVE};
use windypill_core::log;
use windypill_core::panel::cliphist::{ClipHistory, MAX_ITEMS};

/// Bơm hết thông điệp đang chờ của luồng STA.
fn pump() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&msg);
        }
    }
}

/// Chờ một thao tác WinRT trên luồng STA (bơm thông điệp để lời gọi lại tới được); quá 3 giây thì bỏ. Là macro vì
/// kiểu `IAsyncOperation` không được crate `windows` xuất ra để đặt tên.
macro_rules! wait {
    ($op:expr) => {{
        let op = $op;
        let deadline = Instant::now() + Duration::from_secs(3);
        // 0 = AsyncStatus::Started.
        while op.Status()?.0 == 0 && Instant::now() < deadline {
            pump();
            std::thread::sleep(Duration::from_millis(5));
        }
        // Quá hạn mà chưa xong: `GetResults` trả lỗi.
        op.GetResults()
    }};
}
/// Các đoạn chữ gần nhất, mới nhất đầu.
pub fn read() -> ClipHistory {
    std::thread::spawn(|| {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let history = read_here();
        if com {
            unsafe { CoUninitialize() };
        }
        history
    })
    .join()
    .unwrap_or(ClipHistory::Failed)
}

fn read_here() -> ClipHistory {
    let result = || -> windows::core::Result<ClipHistory> {
        let history = wait!(Clipboard::GetHistoryItemsAsync()?)?;
        let status = history.Status()?;
        if status == ClipboardHistoryItemsResultStatus::ClipboardHistoryDisabled {
            return Ok(ClipHistory::Disabled);
        }
        if status != ClipboardHistoryItemsResultStatus::Success {
            log::line(&format!("clip_history_refused status={}", status.0));
            return Ok(ClipHistory::Failed);
        }
        let text = StandardDataFormats::Text()?;
        let mut out = Vec::new();
        for item in history.Items()? {
            if out.len() >= MAX_ITEMS {
                break;
            }
            // Ảnh, file trong lịch sử: bỏ qua; một món lỗi không làm hỏng cả danh sách.
            let content = item.Content()?;
            if content.Contains(&text).unwrap_or(false) {
                if let Ok(s) = (|| -> windows::core::Result<_> { wait!(content.GetTextAsync()?) })() {
                    if !s.to_string().trim().is_empty() {
                        out.push(s.to_string());
                    }
                }
            }
        }
        Ok(ClipHistory::Items(out))
    };
    result().unwrap_or_else(|e| {
        log::line(&format!("clip_history_failed {:#x}", e.code().0));
        ClipHistory::Failed
    })
}
