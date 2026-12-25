# Engine on Windows (MSVC, x64): configure, build, run both test suites and render every golden fixture.
#   powershell -ExecutionPolicy Bypass -File C:\blokdust\tools\win-vm\engine-check.ps1
# Prints "RENDER <fixture> <json>" lines that `pnpm bd win engine` compares with tests/golden/expected.
$ErrorActionPreference = 'Stop'
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Set-Location C:\blokdust
$build = 'C:\blokdust-build\engine'
cmake -S . -B $build -A x64 -DBLOKDUST_BUILD_TESTS=ON -DBLOKDUST_BUILD_TOOLS=ON | Out-Null
if ($LASTEXITCODE) { throw 'configure failed' }
cmake --build $build --config Release --parallel -- /nologo /verbosity:minimal /p:TreatWarningsAsErrors=false
if ($LASTEXITCODE) { throw 'build failed' }
ctest --test-dir $build -C Release --output-on-failure
$ctest = $LASTEXITCODE
$env:CARGO_TARGET_DIR = "$build\cargo"
Set-Location C:\blokdust\engine
cargo test --quiet --locked --workspace
if ($LASTEXITCODE) { $ctest = $LASTEXITCODE }
cargo build --quiet --locked --release -p blokdust-render
if ($LASTEXITCODE) { throw 'renderer build failed' }
Set-Location C:\blokdust
Get-ChildItem tests\golden\*.json | ForEach-Object {
  $out = & "$env:CARGO_TARGET_DIR\release\blokdust_render.exe" $_.FullName
  "RENDER $($_.BaseName) $out"
}
"CTEST_EXIT $ctest"
