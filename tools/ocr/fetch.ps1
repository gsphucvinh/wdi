# Download the OCR engine and models into <Out> (the "ocr" folder next to windypill.exe).
# Every file is checked against a pinned SHA-256; a mismatch deletes it and stops.
param([Parameter(Mandatory = $true)][string]$Out)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$hashes = @{
    'tesseract.5.2.0.nupkg' = '202D82FC7C7D8384DF7DA57206D5E1F456CCDABD648C46E67CDFAA3A911D4795'
    'tesseract50.dll'       = 'DE4D04EC75095374D98F5DD7A60D14D7E2E0F76589DB693ECCF7AE658BE8CB2B'
    'leptonica-1.82.0.dll'  = 'DFCB3E6ED0B16BC55BFDBCF53543CFE42A354B87C3E35BD3A95EEBF005D73E76'
    'vie.traineddata'       = '79DF64CAF7BCFB2A27DF5042ECB6121E196EADA34DA774956995747636D5BFA1'
    'eng.traineddata'       = '7D4322BD2A7749724879683FC3912CB542F19906C83BCC1A52132556427170B2'
}
$models = 'https://github.com/tesseract-ocr/tessdata_fast/raw/87416418657359cb625c412a48b6e1d6d41c29bd'

function Assert-Hash([string]$path) {
    $name = Split-Path $path -Leaf
    $got = (Get-FileHash $path -Algorithm SHA256).Hash
    if ($got -ne $hashes[$name]) { Remove-Item $path -Force; throw "SHA-256 mismatch for ${name}: $got" }
}

function Get-Pinned([string]$url, [string]$path) {
    Invoke-WebRequest $url -OutFile $path -UserAgent 'generic-client' -UseBasicParsing
    Assert-Hash $path
}

New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$work = Join-Path ([IO.Path]::GetTempPath()) ('windypill-ocr-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $work | Out-Null
try {
    $nupkg = Join-Path $work 'tesseract.5.2.0.nupkg'
    Get-Pinned 'https://api.nuget.org/v3-flatcontainer/tesseract/5.2.0/tesseract.5.2.0.nupkg' $nupkg
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($nupkg)
    try {
        foreach ($dll in 'tesseract50.dll', 'leptonica-1.82.0.dll') {
            $entry = $zip.GetEntry("x64/$dll")
            if (-not $entry) { throw "x64/$dll not in package" }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $Out $dll), $true)
            Assert-Hash (Join-Path $Out $dll)
        }
    }
    finally { $zip.Dispose() }
    foreach ($m in 'vie.traineddata', 'eng.traineddata') { Get-Pinned "$models/$m" (Join-Path $Out $m) }
}
finally { Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue }
Get-ChildItem $Out | ForEach-Object { '{0}  {1:N2} MB' -f $_.Name, ($_.Length / 1MB) }
