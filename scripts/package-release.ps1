param(
    [string]$Version = "0.1.0",
    [switch]$CreateShortcuts
)

$ErrorActionPreference = "Stop"

$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$DistRoot = Join-Path $RepoRoot "dist"
$BundleDir = Join-Path $DistRoot "Savewell"
$ZipPath = Join-Path $DistRoot "Savewell-v$Version-windows-x64.zip"
$SumsPath = Join-Path $DistRoot "SHA256SUMS.txt"

$DesktopBin = Join-Path $RepoRoot "target\release\savewell-desktop.exe"
$CliBin = Join-Path $RepoRoot "target\release\savewell.exe"

if (!(Test-Path $DesktopBin) -or !(Test-Path $CliBin)) {
    throw "Release binaries not found. Run 'npm --prefix ui run build' and 'cargo build --release -p savewell-cli -p savewell-desktop' first."
}

Stop-Process -Name "Savewell","savewell-desktop" -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

if (Test-Path $BundleDir) { Remove-Item $BundleDir -Recurse -Force }
if (Test-Path $ZipPath) { Remove-Item $ZipPath -Force }
New-Item -ItemType Directory -Path $BundleDir -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $BundleDir "profiles") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $BundleDir "recipes") -Force | Out-Null

# Copy clean, unmistakable executables
Copy-Item $DesktopBin (Join-Path $BundleDir "Savewell.exe") -Force
Copy-Item $CliBin (Join-Path $BundleDir "savewell-cli.exe") -Force
Copy-Item (Join-Path $RepoRoot "LICENSE") (Join-Path $BundleDir "LICENSE") -Force
Copy-Item (Join-Path $RepoRoot "profiles\*.toml") (Join-Path $BundleDir "profiles") -Force
Copy-Item (Join-Path $RepoRoot "recipes\*.toml") (Join-Path $BundleDir "recipes") -Force

$QuickStart = @"
Savewell v$Version - Calm, Safe Local Game Save Editor
=====================================================

Getting Started
---------------
1. Double-click Savewell.exe to open the desktop app.
2. Pick any auto-detected game save on the left, or drag and drop a save file
   directly onto the window.
3. Make your changes, click "Review and save" to inspect every before/after
   change, and save safely.

Safety First
------------
- Every edit creates an automatic verified backup outside your game folder:
  %LocalAppData%\Savewell\backups\
- You can roll back any change in one click from the History tab.
- Savewell edits only the exact values you change and leaves the rest of your
  save untouched.

Using With AI Assistants (CLI & MCP)
------------------------------------
savewell-cli.exe is the companion command-line and MCP server.
Open Savewell.exe and click "Use with an AI assistant" in the bottom-left corner
to verify the local server and copy the ready-to-paste setup snippet.

Source & Documentation
----------------------
https://github.com/Ahmed-Asif1/Savewell
"@

Set-Content -Path (Join-Path $BundleDir "README.txt") -Value $QuickStart -Encoding UTF8

# Build portable zip archive
Compress-Archive -Path $BundleDir -DestinationPath $ZipPath -CompressionLevel Optimal -Force

# Compute SHA-256 checksums for transparent release verification
$HashDesktop = (Get-FileHash (Join-Path $BundleDir "Savewell.exe") -Algorithm SHA256).Hash.ToLowerInvariant()
$HashCli = (Get-FileHash (Join-Path $BundleDir "savewell-cli.exe") -Algorithm SHA256).Hash.ToLowerInvariant()
$HashZip = (Get-FileHash $ZipPath -Algorithm SHA256).Hash.ToLowerInvariant()

$Sums = @"
$HashZip  Savewell-v$Version-windows-x64.zip
$HashDesktop  Savewell/Savewell.exe
$HashCli  Savewell/savewell-cli.exe
"@
Set-Content -Path $SumsPath -Value $Sums -Encoding ASCII

if ($CreateShortcuts) {
    $TargetExe = Join-Path $BundleDir "Savewell.exe"
    $Wsh = New-Object -ComObject WScript.Shell
    $ShortcutPaths = @(
        (Join-Path ([Environment]::GetFolderPath("Desktop")) "Savewell.lnk"),
        (Join-Path ([Environment]::GetFolderPath("Programs")) "Savewell.lnk")
    )
    foreach ($lnkPath in $ShortcutPaths) {
        $sc = $Wsh.CreateShortcut($lnkPath)
        $sc.TargetPath = $TargetExe
        $sc.WorkingDirectory = $BundleDir
        $sc.IconLocation = "$TargetExe,0"
        $sc.Description = "Savewell - Calm, safe local game save editor"
        $sc.Save()
        Write-Host "Created shortcut: $lnkPath"
    }
}

Write-Host ""
Write-Host "Packaged portable release:"
Get-ChildItem $BundleDir | Select-Object Name, Length | Format-Table -AutoSize
Write-Host "Archive: $ZipPath ($([math]::Round((Get-Item $ZipPath).Length / 1MB, 2)) MB)"
Write-Host "Checksums: $SumsPath"
