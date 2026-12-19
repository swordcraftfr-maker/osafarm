$ErrorActionPreference = 'Stop'
$root = Join-Path $PSScriptRoot 'runtime\ocr\5.5.0'
function Find-OCR {
    $cmd = Get-Command tesseract.exe -ErrorAction SilentlyContinue
    $paths = @((Join-Path $root 'tesseract.exe'), (Join-Path $env:ProgramFiles 'Tesseract-OCR\tesseract.exe'), (Join-Path $env:LOCALAPPDATA 'Programs\Tesseract-OCR\tesseract.exe'))
    if ($cmd) { $paths += $cmd.Source }
    foreach ($exe in $paths) {
        if (!(Test-Path $exe)) { continue }
        $version = & $exe --version 2>$null
        if ($LASTEXITCODE -ne 0 -or ($version | Select-Object -First 1) -notmatch '^tesseract v?5\.5\.0(?:\s|$|\.)') { continue }
        $data = Join-Path (Split-Path $exe) 'tessdata'
        if (!(Test-Path (Join-Path $data 'eng.traineddata'))) { continue }
        $langs = & $exe --tessdata-dir $data --list-langs
        if ($LASTEXITCODE -eq 0 -and $langs -contains 'eng') { return $exe }
    }
}
$exe = Find-OCR
if (!$exe) {
    Write-Host 'Tesseract 5.5.0 absent ou incomplet. Installation via winget.'
    if (!(Get-Command winget -ErrorAction SilentlyContinue)) { throw 'Installez App Installer depuis Microsoft Store puis relancez.' }
    & winget install --id UB-Mannheim.TesseractOCR --exact --version 5.5.0.20241111 --accept-package-agreements --accept-source-agreements
    $exe = Find-OCR
}
if (!$exe) { throw 'Tesseract 5.5.0 ou modele anglais introuvable. Verifiez winget list --id UB-Mannheim.TesseractOCR et le dossier tessdata.' }
New-Item -ItemType Directory -Force -Path $root | Out-Null
[IO.File]::WriteAllText((Join-Path $root 'executable.txt'), $exe)
Write-Host "OCR disponible : $exe"
