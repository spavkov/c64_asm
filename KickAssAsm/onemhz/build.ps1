# Builds the tool (needs Rust, installed with rustup) and the demo: out\onemhz.prg and out\onemhz.d64
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
New-Item -ItemType Directory -Force out | Out-Null
$tc = @()
if (Get-Command rustup -ErrorAction SilentlyContinue) {
    $list = @(rustup toolchain list)      # no default version set: take the first one
    if ($list -and -not ($list -match 'default') -and $list[0] -notmatch '^no ') { $tc = @('+' + ($list[0] -split ' ')[0]) }
}
rustc @tc -O --edition 2021 tools\main.rs -o out\c64tool.exe
if ($LASTEXITCODE) { throw 'the tool did not compile' }
Remove-Item out\c64tool.pdb -ErrorAction SilentlyContinue   # debug file with local paths
.\out\c64tool.exe build demo.cfg -o out\onemhz
if ($LASTEXITCODE) { throw 'the demo did not build' }
'Done: out\onemhz.prg and out\onemhz.d64'
