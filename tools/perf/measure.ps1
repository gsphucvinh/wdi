<#
.SYNOPSIS
  Đo RAM (working set) và CPU khi nghỉ của WindyPill.
.DESCRIPTION
  Khởi động exe, chờ 10 giây ổn định, lấy mẫu mỗi SampleSeconds trong Minutes phút,
  ghi CSV (timestamp,working_set_mb,cpu_percent), in tóm tắt, rồi thoát WindyPill
  bằng event Local\WindyPill.Quit (không Stop-Process: giết tiến trình để lại taskbar ẩn).
  Mã thoát: 0 = trong ngân sách, 1 = vượt ngân sách, 2 = lỗi chạy.
  cpu_percent là % của cả máy (như Task Manager): Δ thời gian CPU / (Δ thời gian thực × số nhân) × 100.
#>
param(
    [Parameter(Mandatory = $true)][string]$ExePath,
    [double]$Minutes = 10,
    [int]$SampleSeconds = 5,
    [double]$MaxWorkingSetMB = 30,
    [double]$MaxCpuPercent = 0.1,
    [string]$OutCsv = "perf.csv",
    [int]$SettleSeconds = 10
)

$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path $ExePath).Path
$cores = [Environment]::ProcessorCount

function Stop-WindyPill([System.Diagnostics.Process]$proc) {
    try {
        [System.Threading.EventWaitHandle]::OpenExisting('Local\WindyPill.Quit').Set() | Out-Null
    } catch {
        Write-Warning "Không mở được event Local\WindyPill.Quit: $($_.Exception.Message)"
    }
    if (-not $proc.WaitForExit(15000)) {
        Write-Warning "WindyPill chưa thoát sau 15 giây. KHÔNG giết tiến trình (taskbar sẽ kẹt ẩn); thoát bằng event Quit hoặc khởi động lại Explorer."
    }
}

$proc = Start-Process -FilePath $exe -PassThru
try {
    Start-Sleep -Seconds $SettleSeconds
    if ($proc.HasExited) { Write-Error "WindyPill đã thoát sớm (mã $($proc.ExitCode))."; exit 2 }

    "timestamp,working_set_mb,cpu_percent" | Set-Content -Encoding utf8 $OutCsv
    $samples = [System.Collections.Generic.List[object]]::new()
    $proc.Refresh()
    $lastCpu = $proc.TotalProcessorTime
    $lastTime = [DateTime]::UtcNow
    $end = $lastTime.AddMinutes($Minutes)

    while ([DateTime]::UtcNow -lt $end) {
        Start-Sleep -Seconds $SampleSeconds
        if ($proc.HasExited) { Write-Error "WindyPill thoát giữa chừng (mã $($proc.ExitCode))."; exit 2 }
        $proc.Refresh()
        $now = [DateTime]::UtcNow
        $cpu = $proc.TotalProcessorTime
        $wsMb = $proc.WorkingSet64 / 1MB
        $cpuPct = ($cpu - $lastCpu).TotalSeconds / (($now - $lastTime).TotalSeconds * $cores) * 100
        $lastCpu = $cpu; $lastTime = $now
        $samples.Add([pscustomobject]@{ ws = $wsMb; cpu = $cpuPct })
        "{0},{1:F2},{2:F4}" -f $now.ToString('o'), $wsMb, $cpuPct | Add-Content -Encoding utf8 $OutCsv
    }
}
finally {
    if (-not $proc.HasExited) { Stop-WindyPill $proc }
}

if ($samples.Count -eq 0) { Write-Error "Không có mẫu nào."; exit 2 }
$avgWs = ($samples | Measure-Object ws -Average).Average
$maxWs = ($samples | Measure-Object ws -Maximum).Maximum
$avgCpu = ($samples | Measure-Object cpu -Average).Average
"avg_ws_mb={0:F2} max_ws_mb={1:F2} avg_cpu_pct={2:F4} samples={3} cores={4}" -f $avgWs, $maxWs, $avgCpu, $samples.Count, $cores

$over = @()
if ($avgWs -gt $MaxWorkingSetMB) { $over += "RAM avg {0:F2} MB > {1} MB" -f $avgWs, $MaxWorkingSetMB }
if ($avgCpu -ge $MaxCpuPercent) { $over += "CPU avg {0:F4}% >= {1}%" -f $avgCpu, $MaxCpuPercent }
if ($over.Count -gt 0) { "OVER BUDGET: " + ($over -join '; '); exit 1 }
"WITHIN BUDGET"
exit 0
