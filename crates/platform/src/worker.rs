//! Việc chặn (WLAN, WinRT, Core Audio…) chạy ở luồng phụ; kết quả về luồng của cửa sổ island.
//!
//! Kết quả không đi trong `LPARAM` (con trỏ sẽ rò nếu message không bao giờ được xử lý, vd. cửa sổ bị huỷ):
//! nó nằm trong một hàng chung `Mutex<Vec<…>>` gắn với `hwnd` đích, còn `PostMessageW(hwnd, WM_WORKER, 0, 0)`
//! chỉ đánh thức luồng island. Luồng island gọi `take_posted(hwnd)` để lấy hết. Post thất bại (cửa sổ đã mất)
//! thì bên gửi tự rút lại phần tử của mình và drop.

use std::any::Any;
use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Mutex;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windypill_core::log;

/// Message đánh thức cửa sổ đích: có kết quả trong hàng, lấy bằng `take_posted`. Không mang dữ liệu.
pub const WM_WORKER: u32 = WM_APP + 2;

/// Payload thay cho kết quả khi việc ở luồng phụ panic hoặc không tạo được luồng (cùng `tag`): bên nhận biết việc đã hỏng.
#[derive(Debug)]
pub struct WorkerPanicked;

type Payload = Box<dyn Any + Send>;

struct Entry {
    hwnd: isize,
    seq: u64,
    tag: u32,
    payload: Payload,
}

struct Queue {
    next_seq: u64,
    items: Vec<Entry>,
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue { next_seq: 1, items: Vec::new() });

thread_local! {
    static IS_WORKER: Cell<bool> = const { Cell::new(false) };
    /// Đang chạy trong callback của hệ thống đã bọc `guard_callback` (panic sẽ bị bắt lại).
    static IN_SYS_CALLBACK: Cell<bool> = const { Cell::new(false) };
}

/// Chạy `f` trong callback của hệ thống (WLAN, Core Audio, thông báo nguồn): panic bị bắt lại (không vượt FFI) và
/// hook panic biết là không cần trả taskbar (`in_system_callback`). `None` nếu `f` panic.
pub fn guard_callback<R>(f: impl FnOnce() -> R) -> Option<R> {
    let was = IN_SYS_CALLBACK.with(|c| c.replace(true));
    let r = catch_unwind(AssertUnwindSafe(f)).ok();
    IN_SYS_CALLBACK.with(|c| c.set(was));
    r
}

/// Luồng hiện tại đang ở trong `guard_callback`.
pub fn in_system_callback() -> bool {
    IN_SYS_CALLBACK.with(|c| c.get())
}

fn queue() -> std::sync::MutexGuard<'static, Queue> {
    // Một luồng panic khi đang giữ khoá không làm hỏng dữ liệu (chỉ push/retain): dùng tiếp.
    QUEUE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Luồng hiện tại là luồng của `run_in_background` (hook panic dùng để không trả taskbar vì lỗi của một việc phụ).
pub fn is_worker_thread() -> bool {
    IS_WORKER.with(|w| w.get())
}

/// Đưa `value` về cửa sổ `hwnd` (gọi từ luồng bất kỳ, vd. callback của hệ thống). Cửa sổ không còn
/// (post thất bại) hoặc `hwnd == 0` thì `value` bị drop ngay.
pub fn post_to<T: Send + 'static>(hwnd: isize, tag: u32, value: T) {
    post_boxed(hwnd, tag, Box::new(value));
}

fn post_boxed(hwnd: isize, tag: u32, payload: Payload) {
    if hwnd == 0 {
        // PostMessageW(NULL) sẽ vào hàng message của luồng gọi, không phải island.
        log::line(&format!("worker_post_no_window tag={tag}"));
        return;
    }
    let seq = {
        let mut q = queue();
        let seq = q.next_seq;
        q.next_seq += 1;
        q.items.push(Entry { hwnd, seq, tag, payload });
        seq
    };
    let ok = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_WORKER, WPARAM(0), LPARAM(0)) }.is_ok();
    if !ok {
        // Rút lại đúng phần tử của mình (nếu luồng island chưa lấy), drop ngoài khoá.
        let taken = {
            let mut q = queue();
            q.items.iter().position(|e| e.seq == seq).map(|i| q.items.remove(i))
        };
        log::line(&format!("worker_post_failed tag={tag} dropped={}", taken.is_some()));
        drop(taken);
    }
}

/// Chạy `job` trên một luồng mới (COM MTA), xong thì đưa kết quả về `hwnd` với `tag`.
/// `job` panic → đưa `WorkerPanicked` thay cho kết quả.
pub fn run_in_background<T: Send + 'static>(hwnd: isize, tag: u32, job: impl FnOnce() -> T + Send + 'static) {
    let spawned = std::thread::Builder::new().name(format!("windypill-worker-{tag}")).spawn(move || {
        IS_WORKER.with(|w| w.set(true));
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let result = catch_unwind(AssertUnwindSafe(job));
        match result {
            Ok(v) => post_to(hwnd, tag, v),
            Err(_) => {
                log::line(&format!("worker_panicked tag={tag}"));
                post_to(hwnd, tag, WorkerPanicked);
            }
        }
        if com {
            unsafe { CoUninitialize() };
        }
    });
    if let Err(e) = spawned {
        // Việc không bao giờ chạy: báo hỏng như panic để bên chờ không đợi mãi.
        log::line(&format!("worker_spawn_failed tag={tag} {e}"));
        post_to(hwnd, tag, WorkerPanicked);
    }
}

/// Lấy (theo thứ tự gửi) mọi kết quả đang chờ của cửa sổ `hwnd`. Gọi khi nhận `WM_WORKER`.
pub fn take_posted(hwnd: isize) -> Vec<(u32, Payload)> {
    let mut q = queue();
    let mut out = Vec::new();
    let mut i = 0;
    while i < q.items.len() {
        if q.items[i].hwnd == hwnd {
            let e = q.items.remove(i);
            out.push((e.tag, e.payload));
        } else {
            i += 1;
        }
    }
    out
}

/// Bỏ mọi kết quả còn chờ của `hwnd` (trước khi huỷ cửa sổ).
pub fn discard_posted(hwnd: isize) {
    let dropped = take_posted(hwnd);
    if !dropped.is_empty() {
        log::line(&format!("worker_discarded n={}", dropped.len()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use windows::core::w;
    use windows::Win32::Foundation::{LRESULT, WPARAM as WP};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, PeekMessageW, RegisterClassW, HWND_MESSAGE, MSG, PM_REMOVE,
        WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW,
    };

    unsafe extern "system" fn proc_(h: HWND, m: u32, w: WP, l: LPARAM) -> LRESULT {
        DefWindowProcW(h, m, w, l)
    }

    fn message_window() -> HWND {
        unsafe {
            let inst = GetModuleHandleW(None).unwrap();
            let wc = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: inst.into(), lpszClassName: w!("WorkerTest"), ..Default::default() };
            RegisterClassW(&wc);
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("WorkerTest"),
                w!(""),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(inst.into()),
                None,
            )
            .unwrap()
        }
    }

    /// Bơm message của luồng test tới khi có `WM_WORKER` cho `hwnd` (tối đa 5 s).
    fn wait_worker(hwnd: HWND) -> bool {
        let end = Instant::now() + Duration::from_secs(5);
        let mut msg = MSG::default();
        while Instant::now() < end {
            unsafe {
                while PeekMessageW(&mut msg, Some(hwnd), 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_WORKER {
                        return true;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    #[test]
    fn background_result_arrives_through_queue() {
        let hwnd = message_window();
        let h = hwnd.0 as isize;
        run_in_background(h, 7, || 40 + 2);
        assert!(wait_worker(hwnd));
        let got = take_posted(h);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, 7);
        assert_eq!(*got[0].1.downcast_ref::<i32>().unwrap(), 42);
        assert!(take_posted(h).is_empty(), "drain leaves nothing behind");
        unsafe { DestroyWindow(hwnd).unwrap() };
    }

    #[test]
    fn panicking_job_posts_marker() {
        let hwnd = message_window();
        let h = hwnd.0 as isize;
        run_in_background(h, 3, || -> u8 { panic!("boom") });
        assert!(wait_worker(hwnd));
        let got = take_posted(h);
        assert_eq!(got.len(), 1);
        assert!(got[0].1.is::<WorkerPanicked>());
        unsafe { DestroyWindow(hwnd).unwrap() };
    }

    struct DropFlag(Arc<AtomicBool>);
    impl Drop for DropFlag {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn post_to_dead_window_drops_payload() {
        let hwnd = message_window();
        let h = hwnd.0 as isize;
        unsafe { DestroyWindow(hwnd).unwrap() };
        let dropped = Arc::new(AtomicBool::new(false));
        post_to(h, 1, DropFlag(dropped.clone()));
        assert!(dropped.load(Ordering::SeqCst), "payload dropped when post fails");
        assert!(take_posted(h).is_empty(), "nothing left queued for the dead window");
    }

    #[test]
    fn post_to_null_window_drops_payload() {
        let dropped = Arc::new(AtomicBool::new(false));
        post_to(0, 1, DropFlag(dropped.clone()));
        assert!(dropped.load(Ordering::SeqCst));
        assert!(take_posted(0).is_empty());
    }

    #[test]
    fn drain_is_per_window_and_in_order() {
        let a = message_window();
        let b = message_window();
        let (ha, hb) = (a.0 as isize, b.0 as isize);
        post_to(ha, 1, "a1");
        post_to(hb, 2, "b1");
        post_to(ha, 3, "a2");
        let got: Vec<u32> = take_posted(ha).into_iter().map(|(t, _)| t).collect();
        assert_eq!(got, vec![1, 3]);
        discard_posted(hb);
        assert!(take_posted(hb).is_empty());
        unsafe {
            DestroyWindow(a).unwrap();
            DestroyWindow(b).unwrap();
        }
    }
}
