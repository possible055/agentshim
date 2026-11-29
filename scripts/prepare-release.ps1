[CmdletBinding()]
param(
    [Parameter(Mandatory, Position = 0)]
    [string]$Version,
    [switch]$AllowDirty,
    [ValidateNotNullOrEmpty()]
    [string]$OfficeVersion
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version 2.0

function ConvertTo-SemVer {
    param([Parameter(Mandatory)][string]$Value)

    $match = [regex]::Match(
        $Value,
        '^(?<major>0|[1-9][0-9]*)\.(?<minor>0|[1-9][0-9]*)\.(?<patch>0|[1-9][0-9]*)(?:-(?<prerelease>[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$'
    )
    if (-not $match.Success) {
        throw "Version must be a valid SemVer value: $Value"
    }

    $preRelease = @()
    if ($match.Groups["prerelease"].Success) {
        $preRelease = @($match.Groups["prerelease"].Value -split '\.')
        foreach ($identifier in $preRelease) {
            if ($identifier -match '^0[0-9]+$') {
                throw "Numeric prerelease identifiers cannot contain leading zeroes: $Value"
            }
        }
    }

    [pscustomobject]@{
        Major = [long]$match.Groups["major"].Value
        Minor = [long]$match.Groups["minor"].Value
        Patch = [long]$match.Groups["patch"].Value
        PreRelease = $preRelease
    }
}

function Compare-SemVer {
    param(
        [Parameter(Mandatory)]$Left,
        [Parameter(Mandatory)]$Right
    )

    foreach ($part in @("Major", "Minor", "Patch")) {
        if ($Left.$part -lt $Right.$part) { return -1 }
        if ($Left.$part -gt $Right.$part) { return 1 }
    }

    $leftHasPreRelease = $Left.PreRelease.Count -gt 0
    $rightHasPreRelease = $Right.PreRelease.Count -gt 0
    if (-not $leftHasPreRelease -and -not $rightHasPreRelease) { return 0 }
    if (-not $leftHasPreRelease) { return 1 }
    if (-not $rightHasPreRelease) { return -1 }

    $count = [Math]::Min($Left.PreRelease.Count, $Right.PreRelease.Count)
    for ($index = 0; $index -lt $count; $index++) {
        $leftIdentifier = $Left.PreRelease[$index]
        $rightIdentifier = $Right.PreRelease[$index]
        $leftNumeric = $leftIdentifier -match '^[0-9]+$'
        $rightNumeric = $rightIdentifier -match '^[0-9]+$'
        if ($leftNumeric -and $rightNumeric) {
            $leftNumber = [long]$leftIdentifier
            $rightNumber = [long]$rightIdentifier
            if ($leftNumber -lt $rightNumber) { return -1 }
            if ($leftNumber -gt $rightNumber) { return 1 }
        } elseif ($leftNumeric -and -not $rightNumeric) {
            return -1
        } elseif (-not $leftNumeric -and $rightNumeric) {
            return 1
        } elseif ($leftIdentifier -cne $rightIdentifier) {
            return [string]::CompareOrdinal($leftIdentifier, $rightIdentifier)
        }
    }

    if ($Left.PreRelease.Count -lt $Right.PreRelease.Count) { return -1 }
    if ($Left.PreRelease.Count -gt $Right.PreRelease.Count) { return 1 }
    return 0
}

function Set-PackageVersion {
    param(
        [Parameter(Mandatory)][string]$Content,
        [Parameter(Mandatory)][string]$NewVersion
    )

    $match = [regex]::Match($Content, '(?m)^version\s*=\s*"([^"]+)"\s*$')
    if (-not $match.Success) {
        throw "Cargo.toml does not contain a package version."
    }
    return $Content.Substring(0, $match.Groups[1].Index) +
        $NewVersion +
        $Content.Substring($match.Groups[1].Index + $match.Groups[1].Length)
}

function Set-LocalDependencyVersion {
    param(
        [Parameter(Mandatory)][string]$Content,
        [Parameter(Mandatory)][string]$Dependency,
        [Parameter(Mandatory)][string]$NewVersion
    )

    $pattern = '(?m)^(' + [regex]::Escape($Dependency) + '\s*=\s*\{[^\r\n}]*\bversion\s*=\s*")[^"]+(")'
    return [regex]::Replace($Content, $pattern, {
        param($match)
        $match.Groups[1].Value + $NewVersion + $match.Groups[2].Value
    })
}

function Update-CargoManifestVersion {
    param(
        [Parameter(Mandatory)][string]$Path,
        [Parameter(Mandatory)][string]$NewVersion
    )

    $content = [IO.File]::ReadAllText($Path)
    $updated = Set-PackageVersion -Content $content -NewVersion $NewVersion
    $updated = Set-LocalDependencyVersion -Content $updated -Dependency "agentshim-core" -NewVersion $NewVersion
    $updated = Set-LocalDependencyVersion -Content $updated -Dependency "agentshim-test-support" -NewVersion $NewVersion
    [IO.File]::WriteAllText($Path, $updated, [Text.UTF8Encoding]::new($false))
}

function Update-JsonPackageVersion {
    param(
        [Parameter(Mandatory)][string]$Path,
        [Parameter(Mandatory)][string]$NewVersion
    )

    $content = [IO.File]::ReadAllText($Path)
    $updated = [regex]::Replace($content, '(?m)^(\s*"version"\s*:\s*)"[^"]+"', "`${1}`"$NewVersion`"")
    $updated = [regex]::Replace($updated, '(?m)("dsh-agentshim-[^"]+"\s*:\s*)"workspace:[^"]+"', "`${1}`"workspace:$NewVersion`"")
    [IO.File]::WriteAllText($Path, $updated, [Text.UTF8Encoding]::new($false))
}

function Normalize-LockDependencies {
    param([Parameter(Mandatory)][string]$Content)

    $normalized = [regex]::Replace($Content, '(?m)^(version|checksum)\s*=\s*"[^"]*"\r?\n', '')
    return $normalized.Replace("`r`n", "`n").Replace("`r", "`n")
}

$repository = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$manifestPath = Join-Path $repository "Cargo.toml"
$coreManifestPath = Join-Path $repository "crates/core/Cargo.toml"
$napiManifestPath = Join-Path $repository "crates/napi/Cargo.toml"
$testSupportManifestPath = Join-Path $repository "crates/test-support/Cargo.toml"
$officeManifestPath = Join-Path $repository "crates/office-read-core/Cargo.toml"
$lockPath = Join-Path $repository "Cargo.lock"

$dshPackagePath = Join-Path $repository "adapters/dsh/package.json"
$platformPackagePaths = @(
    (Join-Path $repository "adapters/dsh/npm/darwin-arm64/package.json"),
    (Join-Path $repository "adapters/dsh/npm/linux-arm64-gnu/package.json"),
    (Join-Path $repository "adapters/dsh/npm/linux-x64-gnu/package.json"),
    (Join-Path $repository "adapters/dsh/npm/win32-x64-msvc/package.json")
)

if (-not $AllowDirty) {
    $status = @(& git -C $repository status --porcelain --untracked-files=all)
    if ($LASTEXITCODE -ne 0) {
        throw "Could not inspect the Git worktree."
    }
    if ($status.Count -gt 0) {
        throw "The Git worktree is dirty. Commit or stash changes first, or pass -AllowDirty explicitly."
    }
}

$requestedSemVer = ConvertTo-SemVer -Value $Version
if ($OfficeVersion) {
    $null = ConvertTo-SemVer -Value $OfficeVersion
}

$remoteTagLines = @(& git -C $repository ls-remote --refs --tags origin "refs/tags/v*")
if ($LASTEXITCODE -ne 0) {
    throw "Could not inspect release tags on origin."
}

$highestReleasedVersion = $null
$highestReleasedSemVer = $null
foreach ($line in $remoteTagLines) {
    $match = [regex]::Match($line, "\trefs/tags/v(?<version>.+)$")
    if (-not $match.Success) {
        continue
    }

    $tagVersion = $match.Groups["version"].Value
    try {
        $tagSemVer = ConvertTo-SemVer -Value $tagVersion
    } catch {
        continue
    }

    if ($null -eq $highestReleasedSemVer -or
        (Compare-SemVer -Left $tagSemVer -Right $highestReleasedSemVer) -gt 0) {
        $highestReleasedVersion = $tagVersion
        $highestReleasedSemVer = $tagSemVer
    }
}

if ($null -ne $highestReleasedSemVer -and
    (Compare-SemVer -Left $requestedSemVer -Right $highestReleasedSemVer) -le 0) {
    throw "Version $Version must be greater than the highest release tag v$highestReleasedVersion on origin."
}

$lockBefore = $null
if (Test-Path -LiteralPath $lockPath -PathType Leaf) {
    $lockBefore = [IO.File]::ReadAllText($lockPath)
}

Update-CargoManifestVersion -Path $manifestPath -NewVersion $Version
Update-CargoManifestVersion -Path $coreManifestPath -NewVersion $Version
Update-CargoManifestVersion -Path $napiManifestPath -NewVersion $Version
Update-CargoManifestVersion -Path $testSupportManifestPath -NewVersion $Version
$officeContent = [IO.File]::ReadAllText($officeManifestPath)
if ($OfficeVersion) {
    $officeContent = Set-PackageVersion -Content $officeContent -NewVersion $OfficeVersion
    $officeRequirement = ($OfficeVersion -split '\+', 2)[0]
    foreach ($path in @($manifestPath, $coreManifestPath)) {
        $content = [IO.File]::ReadAllText($path)
        $updated = Set-LocalDependencyVersion -Content $content -Dependency "agentshim-office-read" -NewVersion $officeRequirement
        [IO.File]::WriteAllText($path, $updated, [Text.UTF8Encoding]::new($false))
    }
}
$officeUpdated = Set-LocalDependencyVersion -Content $officeContent -Dependency "agentshim-test-support" -NewVersion $Version
[IO.File]::WriteAllText($officeManifestPath, $officeUpdated, [Text.UTF8Encoding]::new($false))

Update-JsonPackageVersion -Path $dshPackagePath -NewVersion $Version
foreach ($platformPath in $platformPackagePaths) {
    Update-JsonPackageVersion -Path $platformPath -NewVersion $Version
}

Push-Location $repository
try {
    & cargo update --workspace
    if ($LASTEXITCODE -ne 0) {
        throw "cargo update --workspace failed."
    }
} finally {
    Pop-Location
}

if ($null -ne $lockBefore) {
    $lockAfter = [IO.File]::ReadAllText($lockPath)
    if ((Normalize-LockDependencies -Content $lockAfter) -cne (Normalize-LockDependencies -Content $lockBefore)) {
        throw "Cargo.lock changed beyond dependency versions and checksums. Inspect the working tree and resolve the unexpected lockfile changes."
    }
}

Push-Location (Join-Path $repository "adapters/dsh")
try {
    & pnpm install
    if ($LASTEXITCODE -ne 0) {
        throw "pnpm install in adapters/dsh failed."
    }
} finally {
    Pop-Location
}

Push-Location $repository
try {
    $metadataJson = & cargo metadata --locked --no-deps --format-version 1
    if ($LASTEXITCODE -ne 0) {
        throw "cargo metadata --locked failed."
    }
} finally {
    Pop-Location
}
$metadata = ($metadataJson -join "`n") | ConvertFrom-Json
$expectedCrates = @("agentshim", "agentshim-core", "agentshim-napi", "agentshim-test-support")
foreach ($crateName in $expectedCrates) {
    $pkg = @($metadata.packages | Where-Object { $_.name -eq $crateName })
    if ($pkg.Count -ne 1 -or $pkg[0].version -cne $Version) {
        throw "Cargo metadata reports an unexpected $crateName version: $($pkg[0].version). Expected $Version."
    }
}

$dshPkg = Get-Content -Raw -LiteralPath $dshPackagePath | ConvertFrom-Json
if ($dshPkg.version -cne $Version) {
    throw "DSH package.json reports an unexpected version $($dshPkg.version). Expected $Version."
}
foreach ($platformPath in $platformPackagePaths) {
    $platPkg = Get-Content -Raw -LiteralPath $platformPath | ConvertFrom-Json
    if ($platPkg.version -cne $Version) {
        throw "Platform package $platformPath reports an unexpected version $($platPkg.version). Expected $Version."
    }
}

Write-Host "Prepared agentshim and dsh-agentshim version $Version."
Write-Host "If Cargo.lock changed, regenerate THIRD-PARTY-NOTICES with cargo-about 0.9.3 (cli feature): python3 scripts/generate-third-party-notices.py"
