$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$version = (Select-String -Path "Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
Write-Host "Building Ferrum Launcher $version (release)..."

cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

New-Item -ItemType Directory -Force "dist" | Out-Null
Copy-Item "target\release\FerrumLauncher.exe" "dist\FerrumLauncher.exe" -Force

if ((Test-Path "tools\rcedit.exe") -and (Test-Path "assets\ferrum.ico")) {
    & "tools\rcedit.exe" "dist\FerrumLauncher.exe" `
        --set-icon "assets\ferrum.ico" `
        --set-file-version $version `
        --set-product-version $version `
        --set-version-string "FileDescription" "Ferrum Launcher" `
        --set-version-string "ProductName" "Ferrum Launcher" `
        --set-version-string "CompanyName" "Ferrum" `
        --set-version-string "LegalCopyright" "MIT" `
        --set-version-string "OriginalFilename" "FerrumLauncher.exe"
    if ($LASTEXITCODE -ne 0) { Write-Warning "rcedit failed; executable keeps its existing icon/version" }
}

# The installer is the same binary as the launcher. It switches to the setup
# wizard when the file name contains "setup" or when --setup is passed.
Copy-Item "dist\FerrumLauncher.exe" "dist\FerrumSetup.exe" -Force

Write-Host ""
Write-Host "Done:"
Get-Item "dist\FerrumLauncher.exe", "dist\FerrumSetup.exe" |
    Select-Object Name, Length, LastWriteTime |
    Format-Table -AutoSize
