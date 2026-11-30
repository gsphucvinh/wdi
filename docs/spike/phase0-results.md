# WindyPill — Kết quả Giai đoạn 0 (Spike) và Cổng A

Ngày chạy: 2026-11-30. Bản build: `target\release\windypill.exe` (release, LTO, CRT tĩnh).

## Máy thử

| | Windows 10 | Windows 11 |
| --- | --- | --- |
| Bản | 22H2 (Pro), máy thật | **Chưa có máy** — chưa chạy |
| Màn hình | 1920×1080, 125% (DPI 120), một màn hình | — |
| App khay đang chạy | EVKey, PowerToys 0.83, Zalo, OneDrive, Proton Drive, tai nghe Bluetooth | — |

## Test tự động

- `cargo test --workspace`: __AUTO__
- `cargo test --workspace -- --ignored --test-threads=1`: __IGNORED__

## Đo lúc nghỉ (RAM, CPU)

Ngân sách: trung bình working set và private bytes của WindyPill ≤ `explorer.exe` lúc nghỉ, đo cùng máy cùng script; CPU nghỉ < 0,1%.

Lệnh: `tools\perf\measure.ps1 -Minutes 10 -BaselineProcess explorer -OutCsv perf-baseline-10min.csv` (2026-12-01, Win10 125%, 120 mẫu × 5 giây, 4 nhân).

| | Working set TB | Working set max | Private bytes TB | CPU TB |
| --- | --- | --- | --- | --- |
| WindyPill | 32,90 MB | 51,53 MB | 14,10 MB | 0,0247% |
| `explorer.exe` (mốc) | 195,53 MB | — | 167,75 MB | 0,1228% |

Kết quả: **trong ngân sách**. WindyPill dùng khoảng 17% working set và 8% private bytes của Explorer.

## Bảng kiểm tra

__TABLE__

## Quyết định Cổng A

__GATE__
