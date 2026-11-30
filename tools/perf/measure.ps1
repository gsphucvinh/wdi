<#
.SYNOPSIS
  Đo RAM (working set, private bytes) và CPU khi nghỉ của WindyPill, tùy chọn so với một tiến trình mốc.
.DESCRIPTION
  Khởi động exe, chờ SettleSeconds giây ổn định, lấy mẫu mỗi SampleSeconds trong Minutes phút,
  ghi CSV (timestamp,working_set_mb,private_mb,cpu_percent,base_working_set_mb,base_private_mb,base_cpu_percent),
  in tóm tắt, rồi thoát WindyPill bằng event Local\WindyPill.Quit
  (không Stop-Process: giết tiến trình để lại taskbar ẩn).
  Có -BaselineProcess (ví dụ explorer): ngân sách RAM là trung bình working set và private bytes
  của WindyPill không lớn hơn của tiến trình mốc; -MaxWorkingSetMB bị bỏ qua.
  Nhiều tiến trình cùng tên: lấy tiến trình có MainWindowHandle khác 0 và PID lớn nhất
  (với explorer là tiến trình sở hữu Shell_TrayWnd).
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
    [int]$SettleSeconds = 10,
    [string]$BaselineProcess = ""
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

function Select-BaselineProcess([string]$name) {
    $all = @(Get-Process -Name $name -ErrorAction SilentlyContinue)
    if ($all.Count -eq 0) { return $null }
    $windowed = @($all | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero })
    $pool = if ($windowed.Count -gt 0) { $windowed } else { $all }
    return ($pool | Sort-Object Id -Descending | Select-Object -First 1)
}

$base = $null
if ($BaselineProcess) {
    $base = Select-BaselineProcess $BaselineProcess
    if ($null -eq $base) { Write-Error "Không tìm thấy tiến trình mốc '$BaselineProcess'."; exit 2 }
    "baseline: $BaselineProcess pid=$($base.Id)"
}

$proc = Start-Process -FilePath $exe -PassThru
try {
    Start-Sleep -Seconds $SettleSeconds
    if ($proc.HasExited) { Write-Error "WindyPill đã thoát sớm (mã $($proc.ExitCode))."; exit 2 }

    "timestamp,working_set_mb,private_mb,cpu_percent,base_working_set_mb,base_private_mb,base_cpu_percent" |
        Set-Content -Encoding utf8 $OutCsv
    $samples = [System.Collections.Generic.List[object]]::new()
    $proc.Refresh()
    $lastCpu = $proc.TotalProcessorTime
    if ($base) { $base.Refresh(); $lastBaseCpu = $base.TotalProcessorTime }
    $lastTime = [DateTime]::UtcNow
    $end = $lastTime.AddMinutes($Minutes)

    while ([DateTime]::UtcNow -lt $end) {
        Start-Sleep -Seconds $SampleSeconds
        if ($proc.HasExited) { Write-Error "WindyPill thoát giữa chừng (mã $($proc.ExitCode))."; exit 2 }
        $proc.Refresh()
        $now = [DateTime]::UtcNow
        $elapsedCore = ($now - $lastTime).TotalSeconds * $cores
        $cpu = $proc.TotalProcessorTime
        $s = [pscustomobject]@{
            ws = $proc.WorkingSet64 / 1MB
            priv = $proc.PrivateMemorySize64 / 1MB
            cpu = ($cpu - $lastCpu).TotalSeconds / $elapsedCore * 100
            bws = $null; bpriv = $null; bcpu = $null
        }
        $lastCpu = $cpu
        if ($base) {
            if ($base.HasExited) { Write-Error "Tiến trình mốc đã thoát giữa chừng."; exit 2 }
            $base.Refresh()
            $bc = $base.TotalProcessorTime
            $s.bws = $base.WorkingSet64 / 1MB
            $s.bpriv = $base.PrivateMemorySize64 / 1MB
            $s.bcpu = ($bc - $lastBaseCpu).TotalSeconds / $elapsedCore * 100
            $lastBaseCpu = $bc
        }
        $lastTime = $now
        $samples.Add($s)
        $line = "{0},{1:F2},{2:F2},{3:F4}" -f $now.ToString('o'), $s.ws, $s.priv, $s.cpu
        if ($base) { $line += ",{0:F2},{1:F2},{2:F4}" -f $s.bws, $s.bpriv, $s.bcpu } else { $line += ",,," }
        $line | Add-Content -Encoding utf8 $OutCsv
    }
}
finally {
    if (-not $proc.HasExited) { Stop-WindyPill $proc }
}

if ($samples.Count -eq 0) { Write-Error "Không có mẫu nào."; exit 2 }
function Get-Avg($name) { ($samples | Measure-Object $name -Average).Average }
$avgWs = Get-Avg ws; $avgPriv = Get-Avg priv; $avgCpu = Get-Avg cpu
$maxWs = ($samples | Measure-Object ws -Maximum).Maximum
"windypill: avg_ws_mb={0:F2} max_ws_mb={1:F2} avg_private_mb={2:F2} avg_cpu_pct={3:F4} samples={4} cores={5}" -f `
    $avgWs, $maxWs, $avgPriv, $avgCpu, $samples.Count, $cores

$over = @()
if ($base) {
    $bWs = Get-Avg bws; $bPriv = Get-Avg bpriv; $bCpu = Get-Avg bcpu
    "{0}: avg_ws_mb={1:F2} avg_private_mb={2:F2} avg_cpu_pct={3:F4} pid={4}" -f $BaselineProcess, $bWs, $bPriv, $bCpu, $base.Id
    if ($avgWs -gt $bWs) { $over += "working set {0:F2} MB > {1} {2:F2} MB" -f $avgWs, $BaselineProcess, $bWs }
    if ($avgPriv -gt $bPriv) { $over += "private {0:F2} MB > {1} {2:F2} MB" -f $avgPriv, $BaselineProcess, $bPriv }
} elseif ($avgWs -gt $MaxWorkingSetMB) {
    $over += "RAM avg {0:F2} MB > {1} MB" -f $avgWs, $MaxWorkingSetMB
}
if ($avgCpu -ge $MaxCpuPercent) { $over += "CPU avg {0:F4}% >= {1}%" -f $avgCpu, $MaxCpuPercent }
if ($over.Count -gt 0) { "OVER BUDGET: " + ($over -join '; '); exit 1 }
"WITHIN BUDGET"
exit 0
