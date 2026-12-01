//! Nguồn cho ô tìm đa năng của dashboard: app đã cài (`shell:AppsFolder`), file trong chỉ mục
//! Windows Search, mở app / file / URL, icon nhỏ cho hàng đang hiện.
//!
//! `installed_apps` và `search_files` chặn: chỉ gọi ở luồng phụ. Hàm nào dùng COM tự mở apartment
//! (STA) trên luồng gọi và đóng lại khi xong nếu chính nó đã mở; luồng đã ở MTA thì dùng luôn MTA.
//! WindyPill không tự gọi mạng: `open_url` chỉ đưa URL cho shell.

use std::collections::HashSet;
use std::mem::{offset_of, size_of, ManuallyDrop};
use std::ptr::null_mut;

use windows::core::{w, Error, Interface, Result, GUID, HRESULT, HSTRING, IUnknown, PCWSTR, PWSTR};
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::System::Com::{
    CLSIDFromProgID, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Search::{
    CSearchManager, IAccessor, ICommandText, IDBCreateCommand, IDBCreateSession, IDBInitialize, IRowset,
    ISearchManager, DBACCESSOR_ROWDATA, DBBINDING, DBMEMOWNER_CLIENTOWNED, DBPARAMIO_NOTPARAM, DBPART_STATUS,
    DBPART_VALUE, DBSTATUS_S_OK, HACCESSOR, SEARCH_TERM_PREFIX_ALL,
};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetFileInfoW, SHGetKnownFolderItem, SHOpenFolderAndSelectItems,
    SHParseDisplayName, ShellExecuteW, BHID_EnumItems, KF_FLAG_DEFAULT, SHFILEINFOW, SHGFI_ICON, SHGFI_PIDL,
    SHGFI_SMALLICON, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::Win32::UI::WindowsAndMessaging::{HICON, SW_SHOWNORMAL};
use windypill_core::module::search::{FileHit, InstalledApp};

/// Apartment COM của luồng gọi trong phạm vi một hàm.
struct ComScope(bool);

impl ComScope {
    fn enter() -> Self {
        // S_OK / S_FALSE: mình đã tăng đếm, phải CoUninitialize. RPC_E_CHANGED_MODE: luồng đã ở MTA, dùng luôn.
        ComScope(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for ComScope {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

/// Chuỗi do COM cấp (CoTaskMemAlloc) → `String`, rồi giải phóng.
unsafe fn take_pwstr(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    s
}

// ---------------------------------------------------------------- app đã cài

/// Mọi mục trong `shell:AppsFolder` (Start Menu + app Store), bỏ trùng (tên, launch). Lỗi → rỗng.
pub fn installed_apps() -> Vec<InstalledApp> {
    let _com = ComScope::enter();
    unsafe { enum_apps() }.unwrap_or_default()
}

unsafe fn display_name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    let p = unsafe { item.GetDisplayName(kind) }.ok()?;
    Some(unsafe { take_pwstr(p) })
}

unsafe fn enum_apps() -> Result<Vec<InstalledApp>> {
    let folder: IShellItem = unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) }?;
    let items: IEnumShellItems = unsafe { folder.BindToHandler(None, &BHID_EnumItems) }?;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    loop {
        let mut batch: [Option<IShellItem>; 32] = Default::default();
        let mut got = 0u32;
        unsafe { items.Next(&mut batch, Some(&mut got)) }?;
        if got == 0 {
            break;
        }
        for item in batch.iter().take(got as usize).flatten() {
            let name = unsafe { display_name(item, SIGDN_NORMALDISPLAY) }.unwrap_or_default();
            let launch = unsafe { display_name(item, SIGDN_PARENTRELATIVEPARSING) }.unwrap_or_default();
            if name.is_empty() || launch.is_empty() {
                continue;
            }
            if seen.insert((name.clone(), launch.clone())) {
                out.push(InstalledApp { name, launch });
            }
        }
    }
    Ok(out)
}

/// Mở app đã cài qua `shell:AppsFolder\<launch>`.
pub fn launch_app(launch: &str) -> Result<()> {
    let launch = launch.trim();
    if launch.is_empty() {
        return Err(E_INVALIDARG.into());
    }
    const PREFIX: &str = "shell:AppsFolder\\";
    let bare = match launch.get(..PREFIX.len()) {
        Some(head) if head.eq_ignore_ascii_case(PREFIX) => &launch[PREFIX.len()..],
        _ => launch,
    };
    if bare.is_empty() {
        return Err(E_INVALIDARG.into());
    }
    shell_execute(&format!("{PREFIX}{bare}"))
}

// ---------------------------------------------------------------- file (Windows Search)

/// DBGUID_DEFAULT: phương ngữ SQL mặc định của provider.
const DBGUID_DEFAULT: GUID = GUID::from_u128(0xc8b521fb_5cf3_11ce_ade5_00aa0044773d);
const DBTYPE_WSTR: u16 = 130;
const DBTYPE_BYREF: u16 = 0x4000;
const COLUMNS: usize = 3;

/// Một hàng kết quả: ba chuỗi BYREF (provider cấp, mình giải phóng) và trạng thái từng cột.
#[repr(C)]
struct Row {
    value: [*mut u16; COLUMNS],
    status: [u32; COLUMNS],
}

/// Tối đa `max` file / thư mục khớp `query` theo tên, hỏi chỉ mục Windows Search (`SystemIndex`).
/// Dịch vụ `WSearch` tắt hoặc lỗi → `Err`. Chặn: chỉ gọi ở luồng phụ.
pub fn search_files(query: &str, max: usize) -> Result<Vec<FileHit>> {
    let query = query.trim();
    if query.is_empty() || max == 0 {
        return Ok(Vec::new());
    }
    let _com = ComScope::enter();
    unsafe {
        let manager: ISearchManager = CoCreateInstance(&CSearchManager, None, CLSCTX_LOCAL_SERVER)?;
        let helper = manager.GetCatalog(w!("SystemIndex"))?.GetQueryHelper()?;
        helper.SetQuerySelectColumns(w!("System.ItemPathDisplay,System.ItemNameDisplay,System.ItemType"))?;
        helper.SetQueryContentProperties(w!("System.ItemNameDisplay"))?;
        helper.SetQueryTermExpansion(SEARCH_TERM_PREFIX_ALL)?;
        helper.SetQueryWhereRestrictions(w!("AND SCOPE='file:'"))?;
        helper.SetQuerySorting(w!("System.Search.Rank DESC"))?;
        helper.SetQueryMaxResults(max.min(i32::MAX as usize) as i32)?;
        let sql = take_pwstr(helper.GenerateSQLFromUserQuery(&HSTRING::from(query))?);
        run_sql(&sql, max)
    }
}

/// Chạy `sql` qua OLE DB provider `Search.CollatorDSO`; cột 1..3 = đường dẫn, tên, loại.
unsafe fn run_sql(sql: &str, max: usize) -> Result<Vec<FileHit>> {
    let clsid = unsafe { CLSIDFromProgID(w!("Search.CollatorDSO")) }?;
    let init: IDBInitialize = unsafe { CoCreateInstance(&clsid, None, CLSCTX_INPROC_SERVER) }?;
    unsafe { init.Initialize() }?;
    let session = unsafe { init.cast::<IDBCreateSession>()?.CreateSession(None, &IDBCreateCommand::IID) }?;
    let command: ICommandText =
        unsafe { session.cast::<IDBCreateCommand>()?.CreateCommand(None, &ICommandText::IID) }?.cast()?;
    unsafe { command.SetCommandText(&DBGUID_DEFAULT, &HSTRING::from(sql)) }?;
    let mut unknown: Option<IUnknown> = None;
    unsafe { command.Execute(None, &IRowset::IID, None, None, Some(&mut unknown)) }?;
    let rowset: IRowset = unknown.ok_or_else(|| Error::from(E_FAIL))?.cast()?;
    let accessor: IAccessor = rowset.cast()?;

    let bindings: [DBBINDING; COLUMNS] = std::array::from_fn(|i| DBBINDING {
        iOrdinal: i + 1,
        obValue: offset_of!(Row, value) + i * size_of::<*mut u16>(),
        obLength: 0,
        obStatus: offset_of!(Row, status) + i * size_of::<u32>(),
        pTypeInfo: ManuallyDrop::new(None),
        pObject: null_mut(),
        pBindExt: null_mut(),
        dwPart: (DBPART_VALUE.0 | DBPART_STATUS.0) as u32,
        dwMemOwner: DBMEMOWNER_CLIENTOWNED.0 as u32,
        eParamIO: DBPARAMIO_NOTPARAM.0 as u32,
        cbMaxLen: 0,
        dwFlags: 0,
        wType: DBTYPE_WSTR | DBTYPE_BYREF,
        bPrecision: 0,
        bScale: 0,
    });
    let mut handle = HACCESSOR::default();
    unsafe {
        accessor.CreateAccessor(
            DBACCESSOR_ROWDATA.0 as u32,
            COLUMNS,
            bindings.as_ptr(),
            size_of::<Row>(),
            &mut handle,
            None,
        )
    }?;
    let hits = unsafe { fetch_rows(&rowset, handle, max) };
    let _ = unsafe { accessor.ReleaseAccessor(handle, None) };
    hits
}

unsafe fn fetch_rows(rowset: &IRowset, accessor: HACCESSOR, max: usize) -> Result<Vec<FileHit>> {
    const BATCH: usize = 16;
    let mut hits = Vec::new();
    while hits.len() < max {
        let want = (max - hits.len()).min(BATCH);
        // GetNextRows ghi HROW vào mảng mà ô đầu của `slot` trỏ tới (độ dài `slot` = số hàng xin).
        let mut rows = [0usize; BATCH];
        let mut slot = [null_mut::<usize>(); BATCH];
        slot[0] = rows.as_mut_ptr();
        let mut got = 0usize;
        unsafe { rowset.GetNextRows(0, 0, &mut got, &mut slot[..want]) }?;
        if got == 0 {
            break;
        }
        for &hrow in &rows[..got.min(want)] {
            let mut row = Row { value: [null_mut(); COLUMNS], status: [0; COLUMNS] };
            let ok = unsafe { rowset.GetData(hrow, accessor, &mut row as *mut Row as _) }.is_ok();
            let mut cols: [String; COLUMNS] = Default::default();
            for (i, col) in cols.iter_mut().enumerate() {
                let p = row.value[i];
                // Con trỏ BYREF chỉ hợp lệ khi trạng thái S_OK; trạng thái khác thì không đụng tới.
                if ok && row.status[i] == DBSTATUS_S_OK.0 as u32 && !p.is_null() {
                    *col = unsafe { PCWSTR(p).to_string() }.unwrap_or_default();
                    unsafe { CoTaskMemFree(Some(p as _)) };
                }
            }
            let [path, name, kind] = cols;
            if path.is_empty() {
                continue;
            }
            let name = if name.is_empty() { path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string() } else { name };
            hits.push(FileHit { path, name, is_dir: kind.eq_ignore_ascii_case("Directory") });
        }
        let _ = unsafe { rowset.ReleaseRows(got, rows.as_ptr(), null_mut(), null_mut(), null_mut()) };
        if got < want {
            break;
        }
    }
    hits.truncate(max);
    Ok(hits)
}

// ---------------------------------------------------------------- mở

fn shell_execute(target: &str) -> Result<()> {
    let _com = ComScope::enter();
    let wide = HSTRING::from(target);
    let r = unsafe { ShellExecuteW(None, w!("open"), &wide, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    // ShellExecuteW: giá trị > 32 là thành công.
    if r.0 as isize > 32 {
        Ok(())
    } else {
        // Giá trị ≤ 32 chính là mã lỗi (SE_ERR_* / ERROR_*): đưa nó vào HRESULT thay vì GetLastError (có thể trống).
        Err(Error::from_hresult(HRESULT::from_win32(r.0 as usize as u32)))
    }
}

/// Mở file / thư mục; `reveal` → mở thư mục chứa và chọn sẵn mục đó. `true` nếu shell nhận.
pub fn open_path(path: &str, reveal: bool) -> bool {
    let path = path.trim();
    if path.is_empty() {
        return false;
    }
    if !reveal {
        return shell_execute(path).is_ok();
    }
    let _com = ComScope::enter();
    unsafe {
        let mut pidl: *mut ITEMIDLIST = null_mut();
        if SHParseDisplayName(&HSTRING::from(path), None, &mut pidl, 0, None).is_err() || pidl.is_null() {
            return false;
        }
        // Không truyền mục con: `pidl` là chính mục cần chọn trong thư mục cha.
        let ok = SHOpenFolderAndSelectItems(pidl, None, 0).is_ok();
        CoTaskMemFree(Some(pidl as _));
        ok
    }
}

/// Đưa URL cho shell (trình duyệt mặc định, `search-ms:`, `ms-settings:`…). Chuỗi rỗng / trắng → không gọi
/// shell, trả `false`. `true` nếu shell nhận.
pub fn open_url(url: &str) -> bool {
    let url = url.trim();
    !url.is_empty() && shell_execute(url).is_ok()
}

// ---------------------------------------------------------------- icon

/// Icon nhỏ (cỡ icon nhỏ hệ thống, ~16 DIP) của một đường dẫn file / thư mục hay một app
/// (`shell:AppsFolder\<launch>`). Người gọi sở hữu HICON (`DestroyIcon`); chỉ gọi cho hàng đang hiện
/// và giữ trong bộ nhớ đệm theo khoá như icon app.
pub fn icon_for(target: &str) -> Option<HICON> {
    let target = target.trim();
    if target.is_empty() {
        return None;
    }
    let _com = ComScope::enter();
    unsafe {
        let mut pidl: *mut ITEMIDLIST = null_mut();
        SHParseDisplayName(&HSTRING::from(target), None, &mut pidl, 0, None).ok()?;
        if pidl.is_null() {
            return None;
        }
        let mut info = SHFILEINFOW::default();
        let r = SHGetFileInfoW(
            PCWSTR(pidl as *const u16),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_PIDL | SHGFI_ICON | SHGFI_SMALLICON,
        );
        CoTaskMemFree(Some(pidl as _));
        (r != 0 && !info.hIcon.is_invalid()).then_some(info.hIcon)
    }
}
