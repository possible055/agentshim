[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$ReleaseDirectory,
    [Parameter(Mandatory)]
    [string]$ExpectedVersion
)

$ErrorActionPreference = "Stop"
$testDirectory = Join-Path ([IO.Path]::GetTempPath()) ("agentshim-installer-test-" + [guid]::NewGuid().ToString("N"))

try {
    $binary = Join-Path $testDirectory "agentshim.exe"
    $expectedBinaryVersion = "agentshim $ExpectedVersion"
    $expectedPath = [IO.Path]::GetFullPath($binary).Replace('/', '\')

    for ($attempt = 1; $attempt -le 2; $attempt++) {
        $installerOutput = (& "$PSScriptRoot\install.ps1" -ReleaseDirectory $ReleaseDirectory -InstallDir $testDirectory 6>&1) -join "`n"
        if (-not $installerOutput.Contains("Installed agentshim at $expectedPath")) {
            throw "Installer did not report the expected Windows path on attempt $attempt."
        }
        if (-not $installerOutput.Contains("Installed version: $expectedBinaryVersion")) {
            throw "Installer did not report the expected version on attempt $attempt."
        }
        if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) {
            throw "Installer did not create $binary"
        }
        if (Test-Path -LiteralPath "$binary.old") {
            throw "Installer left a replacement backup at $binary.old"
        }
        $versionOutput = (& $binary --version | Out-String).Trim()
        if ($LASTEXITCODE -ne 0 -or $versionOutput -cne $expectedBinaryVersion) {
            throw "Installed executable reported '$versionOutput'; expected '$expectedBinaryVersion'."
        }
    }
} finally {
    Remove-Item -LiteralPath $testDirectory -Recurse -Force -ErrorAction SilentlyContinue
}
