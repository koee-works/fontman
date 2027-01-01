# Switches a real font on and off with the fontman command and asks Windows,
# from a new process each time, whether it can see it. Meant for CI: it
# changes the fonts registered for the current user, then puts them back.
$ErrorActionPreference = 'Stop'
$work = Join-Path ([IO.Path]::GetTempPath()) "fontman-check-$PID"
$fonts = New-Item -ItemType Directory -Force (Join-Path $work 'fonts')
$env:FONTMAN_DATA_DIR = Join-Path $work 'data'

# Two styles of a font that Windows doesn't come with.
$base = 'https://raw.githubusercontent.com/google/fonts/main/ofl/lobstertwo'
foreach ($f in 'LobsterTwo-Regular.ttf', 'LobsterTwo-Bold.ttf') {
  Invoke-WebRequest "$base/$f" -OutFile (Join-Path $fonts $f)
}

cargo build -q -p fontman --example make_library --bin fontman
if ($LASTEXITCODE) { throw 'build failed' }
cargo run -q -p fontman --example make_library -- $env:FONTMAN_DATA_DIR $fonts
$fontman = './target/debug/fontman.exe'

function Seen {
  $n = powershell -NoProfile -Command "Add-Type -AssemblyName System.Drawing; @((New-Object System.Drawing.Text.InstalledFontCollection).Families | Where-Object Name -eq 'Lobster Two').Count"
  [int]$n -gt 0
}
function Registered {
  $key = Get-Item 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Fonts' -ErrorAction SilentlyContinue
  if (-not $key) { return 0 }
  @($key.Property | Where-Object { $_ -like 'LobsterTwo*(FontManager)' }).Count
}
function Expect($what, $got, $want) {
  if ($got -ne $want) { throw "${what}: expected $want, got $got" }
  Write-Host "ok: $what = $got"
}

Expect 'seen before' (Seen) $false
& $fontman on 'Lobster Two'
Expect 'exit code' $LASTEXITCODE 0
Expect 'seen when on' (Seen) $true
Expect 'kept for the next sign-in' (Registered) 2
& $fontman off 'Lobster Two'
Expect 'exit code' $LASTEXITCODE 0
Expect 'seen when off' (Seen) $false
Expect 'left in the registry' (Registered) 0
Remove-Item -Recurse -Force $work
