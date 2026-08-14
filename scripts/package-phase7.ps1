[CmdletBinding()]
param(
    [string]$ProjectRoot = "",
    [string]$ExecutablePath = "",
    [string]$InstallerPath = "",
    [string]$EvidenceDirectory = "",
    [string]$OutputDirectory = ""
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$ReleaseVersion = "0.1.2"
$Phase = "Phase7"
$FixedTimestamp = [DateTimeOffset]::new(2000, 1, 1, 0, 0, 0, [TimeSpan]::Zero)
$ExcludedTopLevel = @(".git", "target", "node_modules", "dist", "work", "outputs")
$ExcludedDirectoryNames = @("node_modules", "target", "dist", "__pycache__", ".pytest_cache")

if ([string]::IsNullOrWhiteSpace($ProjectRoot)) {
    $ProjectRoot = Split-Path -Parent $PSScriptRoot
}

function Resolve-ExistingPath([string]$Path, [string]$Label) {
    if ([string]::IsNullOrWhiteSpace($Path) -or -not (Test-Path -LiteralPath $Path)) {
        throw "$Label does not exist: $Path"
    }
    return (Resolve-Path -LiteralPath $Path).Path
}

function Assert-Within([string]$Candidate, [string]$Parent, [string]$Label) {
    $candidateFull = [IO.Path]::GetFullPath($Candidate)
    $parentFull = [IO.Path]::GetFullPath($Parent).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    if (-not $candidateFull.StartsWith($parentFull, [StringComparison]::OrdinalIgnoreCase)) {
        throw "$Label must remain within $Parent, got $Candidate"
    }
}

function Get-PortableRelativePath([string]$Base, [string]$Path) {
    $baseFull = [IO.Path]::GetFullPath($Base).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    $pathFull = [IO.Path]::GetFullPath($Path)
    if (-not $pathFull.StartsWith($baseFull, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Path is outside archive root: $Path"
    }
    $relative = $pathFull.Substring($baseFull.Length).Replace('\', '/')
    if ($relative.StartsWith('/') -or $relative -match '^[A-Za-z]:' -or ($relative.Split('/') -contains '..')) {
        throw "Unsafe archive path: $relative"
    }
    return $relative
}

function Test-SourceFileIncluded([string]$Relative) {
    $parts = $Relative.Replace('\', '/').Split('/')
    if ($parts.Count -gt 0 -and $ExcludedTopLevel -contains $parts[0]) { return $false }
    if ($parts | Where-Object { $ExcludedDirectoryNames -contains $_ }) { return $false }
    $name = $parts[-1]
    if ($name.EndsWith('.tmp') -or $name.EndsWith('.pyc') -or $name.EndsWith('~')) { return $false }
    return $true
}

function Copy-SourceTree([string]$Root, [string]$Destination) {
    New-Item -ItemType Directory -Path $Destination | Out-Null
    Get-ChildItem -LiteralPath $Root -File -Recurse | ForEach-Object {
        $relative = Get-PortableRelativePath $Root $_.FullName
        if (Test-SourceFileIncluded $relative) {
            $target = Join-Path $Destination $relative.Replace('/', [IO.Path]::DirectorySeparatorChar)
            $parent = Split-Path -Parent $target
            New-Item -ItemType Directory -Path $parent -Force | Out-Null
            Copy-Item -LiteralPath $_.FullName -Destination $target
        }
    }
}

function Copy-Evidence([string]$Source, [string]$DestinationRoot) {
    if ([string]::IsNullOrWhiteSpace($Source)) { return }
    $resolved = Resolve-ExistingPath $Source "Evidence directory"
    $destination = Join-Path $DestinationRoot "evidence\phase7"
    Get-ChildItem -LiteralPath $resolved -File -Recurse | ForEach-Object {
        $relative = Get-PortableRelativePath $resolved $_.FullName
        if (-not $relative.StartsWith("package/", [StringComparison]::OrdinalIgnoreCase)) {
            $target = Join-Path $destination $relative.Replace('/', [IO.Path]::DirectorySeparatorChar)
            New-Item -ItemType Directory -Path (Split-Path -Parent $target) -Force | Out-Null
            Copy-Item -LiteralPath $_.FullName -Destination $target
        }
    }
}

function Get-OrdinalSortedFileItems([string]$Root) {
    $items = [Collections.Generic.List[object]]::new()
    Get-ChildItem -LiteralPath $Root -File -Recurse | ForEach-Object {
        $items.Add([PSCustomObject]@{
            File = $_
            Relative = Get-PortableRelativePath $Root $_.FullName
        })
    }
    $comparison = [Comparison[object]]{
        param($left, $right)
        return [StringComparer]::Ordinal.Compare([string]$left.Relative, [string]$right.Relative)
    }
    $items.Sort($comparison)
    return $items
}

function Write-InternalManifest([string]$StageRoot) {
    $lines = Get-OrdinalSortedFileItems $StageRoot |
        Where-Object { $_.File.Name -ne "SHA256SUMS.txt" } |
        ForEach-Object { "$( (Get-FileHash -LiteralPath $_.File.FullName -Algorithm SHA256).Hash )  $($_.Relative)" }
    [IO.File]::WriteAllText(
        (Join-Path $StageRoot "SHA256SUMS.txt"),
        (($lines -join "`n") + "`n"),
        [Text.UTF8Encoding]::new($false)
    )
}

function New-DeterministicZip([string]$StageRoot, [string]$ArchivePath, [string]$ArchiveRootName) {
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    if (Test-Path -LiteralPath $ArchivePath) { Remove-Item -LiteralPath $ArchivePath -Force }
    $stream = [IO.File]::Open($ArchivePath, [IO.FileMode]::CreateNew, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
    try {
        $zip = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Create, $false)
        try {
            $files = Get-OrdinalSortedFileItems $StageRoot
            foreach ($item in $files) {
                $entryName = "$ArchiveRootName/$($item.Relative)"
                if ($entryName.Contains('\')) { throw "Non-portable archive member: $entryName" }
                $entry = $zip.CreateEntry($entryName, [IO.Compression.CompressionLevel]::Optimal)
                $entry.LastWriteTime = $FixedTimestamp
                $input = [IO.File]::OpenRead($item.File.FullName)
                $output = $entry.Open()
                try { $input.CopyTo($output) } finally { $output.Dispose(); $input.Dispose() }
            }
        } finally {
            $zip.Dispose()
        }
    } finally {
        $stream.Dispose()
    }
}

function Verify-ExtractedManifest([string]$ExtractedRoot) {
    $manifest = Join-Path $ExtractedRoot "SHA256SUMS.txt"
    if (-not (Test-Path -LiteralPath $manifest)) { throw "Missing internal manifest: $manifest" }
    foreach ($line in [IO.File]::ReadAllLines($manifest, [Text.Encoding]::UTF8)) {
        if ([string]::IsNullOrWhiteSpace($line)) { continue }
        if ($line -notmatch '^([0-9A-Fa-f]{64})  (.+)$') { throw "Malformed manifest line: $line" }
        $relative = $Matches[2]
        if ($relative.Contains('\') -or $relative.StartsWith('/') -or $relative -match '^[A-Za-z]:' -or ($relative.Split('/') -contains '..')) {
            throw "Unsafe internal manifest path: $relative"
        }
        $file = Join-Path $ExtractedRoot $relative.Replace('/', [IO.Path]::DirectorySeparatorChar)
        if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Manifest file missing: $relative" }
        $actual = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
        if ($actual -ne $Matches[1]) { throw "Manifest hash mismatch: $relative" }
    }
}

function Verify-Archive([string]$ArchivePath, [string]$VerificationDirectory, [bool]$SourceOnly) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($ArchivePath)
    try {
        $names = @($zip.Entries | ForEach-Object FullName)
        foreach ($name in $names) {
            if ($name.Contains('\') -or $name.StartsWith('/') -or $name -match '^[A-Za-z]:' -or ($name.Split('/') -contains '..')) {
                throw "Unsafe ZIP member: $name"
            }
            if ($SourceOnly -and $name -match '(?i)\.(exe|msi|dll)$') {
                throw "Executable payload forbidden in source archive: $name"
            }
        }
        $sorted = [string[]]@($names)
        [Array]::Sort($sorted, [StringComparer]::Ordinal)
        if (($names -join "`n") -cne ($sorted -join "`n")) { throw "ZIP members are not lexically ordered" }
    } finally { $zip.Dispose() }

    New-Item -ItemType Directory -Path $VerificationDirectory | Out-Null
    [IO.Compression.ZipFile]::ExtractToDirectory($ArchivePath, $VerificationDirectory)
    $root = @(Get-ChildItem -LiteralPath $VerificationDirectory -Directory)
    if ($root.Count -ne 1) { throw "Archive must contain exactly one root directory" }
    Verify-ExtractedManifest $root[0].FullName
    return $root[0].FullName
}

$ProjectRoot = Resolve-ExistingPath $ProjectRoot "Project root"
if ([string]::IsNullOrWhiteSpace($OutputDirectory)) { $OutputDirectory = Join-Path $ProjectRoot "outputs" }
$OutputDirectory = [IO.Path]::GetFullPath($OutputDirectory)
Assert-Within $OutputDirectory $ProjectRoot "Output directory"
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null

$ExecutablePath = Resolve-ExistingPath $ExecutablePath "Production executable"
$InstallerPath = Resolve-ExistingPath $InstallerPath "NSIS installer"

$workRoot = Join-Path $ProjectRoot "work\package-phase7"
Assert-Within $workRoot $ProjectRoot "Packaging work directory"
if (Test-Path -LiteralPath $workRoot) { Remove-Item -LiteralPath $workRoot -Recurse -Force }
New-Item -ItemType Directory -Path $workRoot | Out-Null

$sourceStage = Join-Path $workRoot "source"
$completeStage = Join-Path $workRoot "complete"
Copy-SourceTree $ProjectRoot $sourceStage
Copy-Evidence $EvidenceDirectory $sourceStage
Write-InternalManifest $sourceStage

Copy-Item -LiteralPath $sourceStage -Destination $completeStage -Recurse
$artifactDirectory = Join-Path $completeStage "artifacts\windows-x86_64"
New-Item -ItemType Directory -Path $artifactDirectory -Force | Out-Null
Copy-Item -LiteralPath $ExecutablePath -Destination (Join-Path $artifactDirectory "tinylogic-desktop.exe")
Copy-Item -LiteralPath $InstallerPath -Destination (Join-Path $artifactDirectory ([IO.Path]::GetFileName($InstallerPath)))
Write-InternalManifest $completeStage

$sourceName = "TinyLogic-$ReleaseVersion-$Phase-source"
$completeName = "TinyLogic-$ReleaseVersion-$Phase-complete"
$sourceZip = Join-Path $OutputDirectory "$sourceName.zip"
$completeZip = Join-Path $OutputDirectory "$completeName.zip"
New-DeterministicZip $sourceStage $sourceZip $sourceName
New-DeterministicZip $completeStage $completeZip $completeName

$verifySource = Verify-Archive $sourceZip (Join-Path $workRoot "verify-source") $true
$verifyComplete = Verify-Archive $completeZip (Join-Path $workRoot "verify-complete") $false

foreach ($required in @("Cargo.toml", "desktop\package.json", "PHASE7_REPORT.md", "PACKAGE_PHASE7.md", "THIRD_PARTY_NOTICES.md", "scripts\package-phase7.ps1")) {
    if (-not (Test-Path -LiteralPath (Join-Path $verifySource $required) -PathType Leaf)) { throw "Required source file missing: $required" }
}
$packagedExe = Join-Path $verifyComplete "artifacts\windows-x86_64\tinylogic-desktop.exe"
$packagedInstaller = Join-Path $verifyComplete ("artifacts\windows-x86_64\" + [IO.Path]::GetFileName($InstallerPath))
if ((Get-FileHash $packagedExe -Algorithm SHA256).Hash -ne (Get-FileHash $ExecutablePath -Algorithm SHA256).Hash) {
    throw "Packaged executable does not match final build output"
}
if ((Get-FileHash $packagedInstaller -Algorithm SHA256).Hash -ne (Get-FileHash $InstallerPath -Algorithm SHA256).Hash) {
    throw "Packaged installer does not match final build output"
}

$outerManifest = Join-Path $OutputDirectory "TinyLogic-$ReleaseVersion-$Phase-SHA256SUMS.txt"
$outerLines = @($sourceZip, $completeZip) | ForEach-Object {
    "$( (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash )  $([IO.Path]::GetFileName($_))"
}
[IO.File]::WriteAllText($outerManifest, (($outerLines -join "`n") + "`n"), [Text.UTF8Encoding]::new($false))

$result = [ordered]@{
    version = $ReleaseVersion
    sourceZip = @{ path = $sourceZip; bytes = (Get-Item $sourceZip).Length; sha256 = (Get-FileHash $sourceZip -Algorithm SHA256).Hash }
    completeZip = @{ path = $completeZip; bytes = (Get-Item $completeZip).Length; sha256 = (Get-FileHash $completeZip -Algorithm SHA256).Hash }
    manifest = $outerManifest
    portableMemberPaths = $true
    sourceExecutablePayloads = 0
    internalManifestsVerified = $true
    nativeArtifactsMatchBuild = $true
}
$result | ConvertTo-Json -Depth 5
