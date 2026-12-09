$ErrorActionPreference = "Stop"

$RootDir = (Resolve-Path "$PSScriptRoot\..\..").Path
Set-Location $RootDir

$VersionLine = Select-String -Path "Cargo.toml" -Pattern '^version = "(.*)"' | Select-Object -First 1
$Version = $VersionLine.Matches[0].Groups[1].Value
$DistDir = Join-Path $RootDir "dist"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

Write-Host "==> [1/3] 编译 Release 二进制..."
cargo build --release

Write-Host "==> [2/3] 导出单文件便携版..."
$PortableExe = Join-Path $DistDir "Standby-$Version-windows-x64-portable.exe"
Copy-Item "target\release\standby.exe" $PortableExe -Force
Write-Host "  Portable: $PortableExe"

Write-Host "==> [3/3] 检查 Inno Setup 并生成安装包..."
$Iscc = Get-Command iscc -ErrorAction SilentlyContinue
if (-not $Iscc) {
    $DefaultIscc = "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
    if (Test-Path $DefaultIscc) {
        $Iscc = Get-Command $DefaultIscc
    }
}

if ($Iscc) {
    & $Iscc.Source "/DMyAppVersion=$Version" "packaging\windows\standby.iss"
    Write-Host "  Installer: $DistDir\Standby-$Version-windows-x64-setup.exe"
} else {
    Write-Host "未检测到 Inno Setup (ISCC.exe)，已跳过 Setup 安装包生成（便携版 exe 已就绪）。"
}
