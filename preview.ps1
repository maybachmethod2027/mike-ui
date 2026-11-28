[CmdletBinding()]
param(
    [string]$App,
    [string]$Example,
    [string]$States = "home",
    [int]$Width = 1180,
    [int]$Height = 780,
    [string]$Cursor,
    [string]$Colors,
    [string]$Scale,
    [string]$Scroll,
    [string]$Section,
    [string]$Set,
    [string]$Tag,
    [switch]$Open,
    [switch]$Release
)

$ErrorActionPreference = "Stop"
$kit = $PSScriptRoot

function Find-App {
    $folder = Split-Path $kit -Parent
    while ($folder) {
        if (Test-Path (Join-Path $folder "Cargo.toml")) { return $folder }
        $folder = Split-Path $folder -Parent
    }
    return $kit
}

function Copy-Changed([string]$From, [string]$To) {
    if (-not (Test-Path $From)) { return }
    $root = (Resolve-Path $From).Path
    Get-ChildItem $root -Recurse -File | ForEach-Object {
        $target = Join-Path $To $_.FullName.Substring($root.Length).TrimStart('\')
        $same = (Test-Path $target) -and ((Get-FileHash $target).Hash -eq (Get-FileHash $_.FullName).Hash)
        if (-not $same) {
            New-Item -ItemType Directory -Force (Split-Path $target -Parent) | Out-Null
            Copy-Item $_.FullName $target -Force
        }
    }
}

function Write-Changed([string]$Path, [string]$Text) {
    $old = if (Test-Path $Path) { [IO.File]::ReadAllText($Path) } else { $null }
    if ($old -ne $Text) {
        New-Item -ItemType Directory -Force (Split-Path $Path -Parent) | Out-Null
        [IO.File]::WriteAllText($Path, $Text, (New-Object Text.UTF8Encoding $false))
    }
}

function Hide-FromGit([string]$Root, [string]$Entry) {
    $top = git -C $Root rev-parse --show-toplevel 2>$null
    if (-not $top) { return }
    $common = git -C $Root rev-parse --git-common-dir
    if (-not [IO.Path]::IsPathRooted($common)) { $common = Join-Path $Root $common }
    $exclude = Join-Path $common "info\exclude"
    $relative = (Join-Path $Root $Entry).Substring((Resolve-Path $top).Path.Length).TrimStart('\').Replace('\', '/')
    $lines = if (Test-Path $exclude) { Get-Content $exclude } else { @() }
    if ($lines -notcontains $relative) {
        New-Item -ItemType Directory -Force (Split-Path $exclude -Parent) | Out-Null
        Add-Content $exclude $relative
    }
}

function Build([string[]]$Arguments) {
    $jobs = [Math]::Max(1, [int]([Environment]::ProcessorCount / 2))
    $all = @("build", "-j", "$jobs") + $Arguments
    if ($Release) { $all += "--release" }
    $process = Start-Process cargo -ArgumentList $all -NoNewWindow -PassThru
    $null = $process.Handle
    try { $process.PriorityClass = "BelowNormal" } catch {}
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) { throw "build failed" }
}

function Build-Harness([string]$Root) {
    $harness = Join-Path $Root "harness"
    if (-not (Test-Path (Join-Path $harness "harness.rs"))) {
        Copy-Changed (Join-Path $kit "harness\template") $harness
        Hide-FromGit $Root "harness"
        throw "Harness scaffold written to $harness. Fill harness.rs with fake state, then run again."
    }
    Hide-FromGit $Root "harness"
    $settings = Get-Content (Join-Path $harness "harness.json") -Raw -ErrorAction SilentlyContinue | ConvertFrom-Json
    $parent = if ($settings.parent) { $settings.parent } else { "" }
    $include = if ($settings.include) { @($settings.include) } else { @("assets") }

    $crate = Join-Path $Root "target\harness\crate"
    $source = Join-Path $crate "src"
    Copy-Changed (Join-Path $Root "src") $source
    foreach ($folder in $include) { Copy-Changed (Join-Path $Root $folder) (Join-Path $crate $folder) }
    Copy-Changed (Join-Path $harness "fixtures") (Join-Path $crate "fixtures")
    if (Test-Path (Join-Path $Root "build.rs")) { Copy-Item (Join-Path $Root "build.rs") (Join-Path $crate "build.rs") -Force }

    $stubs = Join-Path $harness "stubs"
    if (Test-Path $stubs) {
        $stubRoot = (Resolve-Path $stubs).Path
        Get-ChildItem $stubRoot -Recurse -File | ForEach-Object {
            $relative = $_.FullName.Substring($stubRoot.Length).TrimStart('\')
            $real = Join-Path (Join-Path $Root "src") $relative
            if (Test-Path $real) {
                $kept = [IO.Path]::ChangeExtension((Join-Path $source $relative), $null).TrimEnd('.') + "_real.rs"
                Write-Changed $kept ([IO.File]::ReadAllText($real))
            }
            Write-Changed (Join-Path $source $relative) ([IO.File]::ReadAllText($_.FullName))
        }
    }

    $main = [IO.File]::ReadAllText((Join-Path $Root "src\main.rs"))
    $main = ([regex]"fn main\(\)").Replace($main, "#[allow(dead_code)]`nfn app_main()", 1)
    $harnessText = [IO.File]::ReadAllText((Join-Path $harness "harness.rs"))
    if ($parent) {
        $flat = Join-Path $Root "src\$parent.rs"
        $nested = Join-Path $Root "src\$parent\mod.rs"
        $parentFile = if (Test-Path $flat) { $flat } else { $nested }
        $parentTarget = Join-Path $source $parentFile.Substring((Join-Path $Root "src").Length).TrimStart('\')
        Write-Changed $parentTarget ([IO.File]::ReadAllText($parentFile) + "`npub mod harness;`n")
        Write-Changed (Join-Path $source "$parent\harness.rs") $harnessText
        $main += "`nfn main() {`n    $($parent)::harness::main()`n}`n"
    } else {
        Write-Changed (Join-Path $source "harness.rs") $harnessText
        $main += "`nmod harness;`n`nfn main() {`n    harness::main()`n}`n"
    }
    Write-Changed (Join-Path $source "main.rs") $main

    $manifest = [IO.File]::ReadAllText((Join-Path $Root "Cargo.toml"))
    $manifest = [regex]::Replace($manifest, 'path\s*=\s*"([^"]+)"', {
        param($match)
        $path = $match.Groups[1].Value
        if ($path -like "src/*" -or $path -like "src\*") { return $match.Value }
        $joined = if ([IO.Path]::IsPathRooted($path)) { $path } else { Join-Path $Root $path }
        $whole = [IO.Path]::GetFullPath($joined).Replace('\', '/')
        return "path = `"$whole`""
    })
    foreach ($name in @($settings.drop)) {
        if ($name) { $manifest = [regex]::Replace($manifest, "(?m)^$([regex]::Escape($name))\s*=.*\r?\n", "") }
    }
    if ($manifest -notmatch "(?m)^\[workspace\]") { $manifest += "`n[workspace]`n" }
    Write-Changed (Join-Path $crate "Cargo.toml") $manifest
    $lock = Join-Path $Root "Cargo.lock"
    if ((Test-Path $lock) -and -not (Test-Path (Join-Path $crate "Cargo.lock"))) { Copy-Item $lock (Join-Path $crate "Cargo.lock") }

    $targetFolder = Join-Path $Root "target\harness"
    Build @("--manifest-path", (Join-Path $crate "Cargo.toml"), "--target-dir", $targetFolder)
    $name = ([regex]'(?ms)^\[package\].*?^name\s*=\s*"([^"]+)"').Match($manifest).Groups[1].Value
    $profile = if ($Release) { "release" } else { "debug" }
    return Join-Path $targetFolder "$profile\$name.exe"
}

function Build-Example([string]$Name) {
    Build @("--manifest-path", (Join-Path $kit "Cargo.toml"), "--example", $Name)
    $profile = if ($Release) { "release" } else { "debug" }
    return Join-Path $kit "target\$profile\examples\$Name.exe"
}

$root = if ($App) { (Resolve-Path $App).Path } else { Find-App }
if ($root -eq $kit -and -not $Example) { $Example = "gallery" }
$exe = if ($Example) { Build-Example $Example } else { Build-Harness $root }
$shots = Join-Path $(if ($Example) { $kit } else { $root }) "target\preview"
New-Item -ItemType Directory -Force $shots | Out-Null

$fixed = @{ SIZE = "$Width,$Height"; CURSOR = $Cursor; COLORS = $Colors; SCALE = $Scale; SCROLL = $Scroll; SECTION = $Section }
$extra = @{}
foreach ($pair in ($Set -split ",")) {
    $name, $value = $pair -split "=", 2
    if ($name -and $value) { $extra[$name.Trim().ToUpper()] = $value.Trim() }
}
$names = @($fixed.Keys) + @($extra.Keys) + @("STATE", "SHOT", "STILL")

function Set-Variables([string]$State, [string]$Shot) {
    foreach ($name in $names) { Remove-Item "Env:MIKE_$name" -ErrorAction SilentlyContinue }
    foreach ($name in $fixed.Keys) { if ($fixed[$name]) { Set-Item "Env:MIKE_$name" $fixed[$name] } }
    foreach ($name in $extra.Keys) { Set-Item "Env:MIKE_$name" $extra[$name] }
    $env:MIKE_STATE = $State
    if ($Shot) { $env:MIKE_SHOT = $Shot }
}

try {
    foreach ($state in ($States -split "," | ForEach-Object { $_.Trim() } | Where-Object { $_ })) {
        if ($Open) {
            Set-Variables $state $null
            Start-Process $exe
            continue
        }
        $suffix = if ($Tag) { "-$Tag" } elseif ($Cursor) { "-hover" } else { "" }
        $shot = Join-Path $shots "$state-${Width}x$Height$suffix.png"
        Remove-Item $shot -ErrorAction SilentlyContinue
        Set-Variables $state $shot
        $process = Start-Process $exe -PassThru -NoNewWindow
        if (-not $process.WaitForExit(30000)) {
            $process.Kill()
            throw "$state did not finish"
        }
        if (-not (Test-Path $shot)) { throw "$state wrote no shot" }
        Write-Output $shot
    }
} finally {
    foreach ($name in $names) { Remove-Item "Env:MIKE_$name" -ErrorAction SilentlyContinue }
}
