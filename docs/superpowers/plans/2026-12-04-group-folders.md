# Nhóm tiện ích kiểu thư mục — kế hoạch

**Spec:** `docs/superpowers/specs/2026-12-04-group-folders-design.md` (Bill duyệt 2026-12-04, "Duyệt, build").
**Cách làm:** trong phiên này, không subagent. Không commit (Bill bảo mới commit). Mỗi task: test model rồi `cargo test --target-dir target-1e`.

## Review Focus
- Nhóm rỗng, nhóm nhiều hơn số ô con: không panic, vẫn mở được.
- Kéo rồi thả lên chính nó / ngoài trang / lúc danh sách ô đổi: không đổi gì.
- Chuỗi lưu hỏng hoặc bản `ToolGroups` cũ: đọc được, id lạ bị bỏ.
- Bỏ ghim ô đang ở trong nhóm, ghim lại: không mất, không trùng.
- Bấm thường (không kéo quá 6 DIP) vẫn là bấm.

## Task 1 — `crates/core/src/module/groups.rs`
`ToolBoard { items: Vec<BoardItem> }`, `BoardItem::{Tool, Group(ToolGroup{name,size,tiles})}`, `GroupSize::{Small,Wide,Large}`, `BoardKey::{Tool,Group(n)}`, `BoardDrop::{Onto,Before,After,End,Out}`; `sync, new_group, move_into, take_out, drop_item, rename, set_size, dissolve, serialize, parse, parse_legacy`.
`GroupCmd::{New,Rename,Delete,Size}`; `TileCmd::{Unpin,Group,NewGroup,Ungroup}`.

## Task 2 — layout, model, menu, lưu
`Row::Board`, `layout::{place_spans, group_slot_rects, DropSpot, PanelLayout::drop_at/draggable}`; `Screen::Group`; `Action::{TileMenu, GroupMenu{size}, BoardMenu, SaveBoard}`; `PanelInput::Drop`; `load_board/save_board`.

## Task 3 — render, chuột
Vẽ khối nhóm 3 cỡ; chuột phải vùng trống; hiệu ứng lớp phủ khi vuốt (150 ms); kéo-thả (ngưỡng 6 DIP, tự cuộn mép, ESC huỷ).

## Task 4 — test, build release, chạy lại, cập nhật HANDOFF
