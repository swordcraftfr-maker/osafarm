$ErrorActionPreference = 'Stop'
$root = Join-Path $PSScriptRoot 'runtime\ocr\5.5.0'
$exe = Join-Path $root 'tesseract.exe'
$model = Join-Path $root 'tessdata\eng.traineddata'
$modelHash = '7D4322BD2A7749724879683FC3912CB542F19906C83BCC1A52132556427170B2'
function Ready {
    if (!(Test-Path $exe) -or !(Test-Path $model)) { return $false }
    if ((Get-FileHash $model -Algorithm SHA256).Hash -ne $modelHash) { return $false }
    $version = & $exe --version 2>$null
    return ($LASTEXITCODE -eq 0 -and ($version | Select-Object -First 1) -match '^tesseract v?5\.5\.0(?:\s|$|\.)')
}
if (Ready) { exit 0 }
New-Item -ItemType Directory -Force -Path $root | Out-Null
$tmp = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString() + '.exe')
try {
    Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/tesseract-ocr/tesseract/releases/download/5.5.0/tesseract-ocr-w64-setup-5.5.0.20241111.exe' -OutFile $tmp
    if ((Get-FileHash $tmp -Algorithm SHA256).Hash -ne 'F3FC4236425B690C8BE756F35793F77394EE004BE0A6460A440C754D892F68BC') { throw 'Empreinte installateur OCR incorrecte' }
    $p = Start-Process -FilePath $tmp -ArgumentList "/S /D=$root" -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "Installation OCR : $($p.ExitCode)" }
    New-Item -ItemType Directory -Force -Path (Split-Path $model) | Out-Null
    Invoke-WebRequest -UseBasicParsing -Uri 'https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/923915d4ced2a7235221788285785a29c4a42d4a/eng.traineddata' -OutFile $model
    if (!(Ready)) { throw 'Runtime OCR non valide' }
} finally { Remove-Item $tmp -Force -ErrorAction SilentlyContinue }
