[CmdletBinding()]
param(
    [string]$Version,
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "agentshim\bin"),
    [string]$ReleaseDirectory
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version 2.0

$DefaultVersion = "" # @agentshim:default-version

function Get-ReplacementErrorCode {
    param([System.Management.Automation.ErrorRecord]$ErrorRecord)

    $exception = $ErrorRecord.Exception
    while ($null -ne $exception) {
        $candidate = $exception.HResult -band 0xFFFF
        if ($candidate -in 5, 32, 33, 183) {
            return $candidate
        }
        $exception = $exception.InnerException
    }
}

function Get-ReplacementFailureMessage {
    param(
        [Parameter(Mandatory)]
        [string]$Destination,
        [Parameter(Mandatory)]
        [System.Management.Automation.ErrorRecord]$ErrorRecord
    )

    $errorCode = Get-ReplacementErrorCode -ErrorRecord $ErrorRecord
    $detail = $ErrorRecord.Exception.Message
    $reason = switch ($errorCode) {
        5 { "Access was denied while replacing the destination." }
        32 { "The destination is in use by another process. Stop Codex and any active agentshim process, then retry." }
        33 { "The destination is locked by another process. Stop Codex and any active agentshim process, then retry." }
        183 { "A file already exists at the replacement path." }
        default { "The replacement operation failed." }
    }

    if ($errorCode -in 5, 32, 33, 183) {
        return "Could not replace $Destination. $reason Windows error $($errorCode): $detail"
    }
    return "Could not replace $Destination. $reason $detail"
}

if (-not [Environment]::Is64BitOperatingSystem) {
    throw "agentshim requires 64-bit Windows."
}
if (-not $InstallDir) {
    throw "InstallDir is required."
}

[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$target = switch ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture) {
    X64 { "x86_64-pc-windows-msvc"; break }
    default { throw "Unsupported Windows architecture: $([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture)" }
}
$temporaryDirectory = Join-Path ([IO.Path]::GetTempPath()) ("agentshim-install-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $temporaryDirectory | Out-Null

try {
    if ($ReleaseDirectory) {
        $archive = @(Get-ChildItem -LiteralPath $ReleaseDirectory -Filter "agentshim-*-$target.zip" -File)
        if ($archive.Count -ne 1) {
            throw "Expected exactly one Windows release archive in $ReleaseDirectory."
        }
        $archivePath = $archive.FullName
        $checksumPath = "$archivePath.sha256"
        if (-not (Test-Path -LiteralPath $checksumPath -PathType Leaf)) {
            throw "Missing checksum file: $checksumPath"
        }
    } else {
        $resolvedVersion = $Version
        if (-not $resolvedVersion) { $resolvedVersion = $DefaultVersion }
        if ($resolvedVersion) {
            $tag = if ($resolvedVersion.StartsWith("v")) { $resolvedVersion } else { "v$resolvedVersion" }
            $releaseUrl = "https://api.github.com/repos/possible055/agentshim/releases/tags/$tag"
        } else {
            $releaseUrl = "https://api.github.com/repos/possible055/agentshim/releases/latest"
        }

        $headers = @{ Accept = "application/vnd.github+json" }
        $release = Invoke-RestMethod -Uri $releaseUrl -Headers $headers
        $archiveAsset = @($release.assets | Where-Object { $_.name -like "agentshim-*-$target.zip" })
        if ($archiveAsset.Count -ne 1) {
            throw "The release does not contain exactly one Windows archive."
        }
        $checksumAsset = @($release.assets | Where-Object { $_.name -eq ($archiveAsset[0].name + ".sha256") })
        if ($checksumAsset.Count -ne 1) {
            throw "The release does not contain the archive checksum."
        }

        $archivePath = Join-Path $temporaryDirectory $archiveAsset[0].name
        $checksumPath = "$archivePath.sha256"
        Invoke-WebRequest -Uri $archiveAsset[0].browser_download_url -OutFile $archivePath
        Invoke-WebRequest -Uri $checksumAsset[0].browser_download_url -OutFile $checksumPath
    }

    $checksumLine = Get-Content -LiteralPath $checksumPath | Select-Object -First 1
    if ($checksumLine -notmatch '^([0-9a-fA-F]{64})\s+\*?(.+)$') {
        throw "Invalid checksum file: $checksumPath"
    }
    if ($Matches[2] -ne (Split-Path -Leaf $archivePath)) {
        throw "Checksum filename does not match the release archive."
    }
    $expectedHash = $Matches[1].ToLowerInvariant()
    $actualHash = (Get-FileHash -LiteralPath $archivePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actualHash -ne $expectedHash) {
        throw "Checksum verification failed for $(Split-Path -Leaf $archivePath)."
    }

    $extractDirectory = Join-Path $temporaryDirectory "extract"
    New-Item -ItemType Directory -Path $extractDirectory | Out-Null
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::ExtractToDirectory($archivePath, $extractDirectory)
    $binary = @(Get-ChildItem -LiteralPath $extractDirectory -Filter "agentshim.exe" -File -Recurse)
    if ($binary.Count -ne 1) {
        throw "The release archive does not contain exactly one agentshim.exe."
    }

    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    $installPath = (Resolve-Path -LiteralPath $InstallDir).Path
    $destination = [IO.Path]::GetFullPath((Join-Path $installPath "agentshim.exe"))
    $staged = [IO.Path]::GetFullPath((Join-Path $installPath (".agentshim-" + [guid]::NewGuid().ToString("N") + ".exe")))
    Copy-Item -LiteralPath $binary[0].FullName -Destination $staged
    $versionOutput = (& $staged --version | Out-String).Trim()
    if ($LASTEXITCODE -ne 0) {
        throw "The downloaded agentshim executable failed verification."
    }
    if (-not $versionOutput) {
        throw "The downloaded agentshim executable did not report a version."
    }

    $backup = "$destination.old"
    Remove-Item -LiteralPath $backup -Force -ErrorAction SilentlyContinue
    $replacementCompleted = $false
    try {
        if (Test-Path -LiteralPath $destination -PathType Leaf) {
            $replacementWait = [Diagnostics.Stopwatch]::StartNew()
            while ($true) {
                try {
                    [IO.File]::Replace($staged, $destination, $backup, $true)
                    break
                } catch {
                    $errorCode = Get-ReplacementErrorCode -ErrorRecord $_
                    if ($errorCode -notin 32, 33 -or $replacementWait.ElapsedMilliseconds -ge 2000 -or
                        (Test-Path -LiteralPath $backup) -or
                        -not [IO.File]::Exists($staged) -or -not [IO.File]::Exists($destination)) {
                        throw
                    }
                    Start-Sleep -Milliseconds 50
                }
            }
        } else {
            Move-Item -LiteralPath $staged -Destination $destination
        }
        $replacementCompleted = $true
        Remove-Item -LiteralPath $backup -Force -ErrorAction SilentlyContinue
    } catch {
        Remove-Item -LiteralPath $staged -Force -ErrorAction SilentlyContinue
        if (-not $replacementCompleted -and (Test-Path -LiteralPath $backup -PathType Leaf) -and -not (Test-Path -LiteralPath $destination)) {
            Move-Item -LiteralPath $backup -Destination $destination
        }
        throw (Get-ReplacementFailureMessage -Destination $destination -ErrorRecord $_)
    }

    $displayDestination = $destination.Replace('/', '\')
    Write-Host "Installed agentshim at $displayDestination"
    Write-Host "Installed version: $versionOutput"
    Write-Host "Set command = '$displayDestination' in your Codex MCP configuration."
} finally {
    Remove-Item -LiteralPath $temporaryDirectory -Recurse -Force -ErrorAction SilentlyContinue
}
