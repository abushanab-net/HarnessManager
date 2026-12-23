<#
.SYNOPSIS
  Creates the Firebase side of phone push alerts and prepares the relay's files.

.DESCRIPTION
  Run it after signing in once with:  npx -y firebase-tools login
  It is safe to run again: what exists is reused.

  1. Creates the Firebase project (or reuses it) and its Android app net.abushanab.harnessmanager.
  2. Downloads the app's google-services.json.
  3. Opens the console page for the service-account key, waits for the file you download, and keeps it as firebase.json.
  4. Makes the relay's signing key (relay.key) once, and writes the relay's config.json.
  5. Stores google-services.json as the GitHub secret ANDROID_GOOGLE_SERVICES_JSON in both repositories.
  6. Copies google-services.json into the phone worktrees whose .gitignore covers it.

  Everything stays in -OutDir (default: ~\.hrm-push), readable by you only. Nothing goes into a repository.
#>
param(
  [string]$ProjectId = "",
  [string]$OutDir = (Join-Path $HOME ".hrm-push"),
  [string]$KeyFile = "",
  [switch]$SkipSecrets
)
$ErrorActionPreference = "Stop"
$Package = "net.abushanab.harnessmanager"
$Repos = @("abushanab-net/HarnessManager-mobile", "abushanab-net/HarnessManager")

function Invoke-Firebase([string[]]$FbArgs) {
  $out = & npx -y firebase-tools @FbArgs --non-interactive 2>&1 | Where-Object { "$_" -notmatch "^npm (warn|notice)" }
  if ($LASTEXITCODE -ne 0) { throw "firebase $($FbArgs -join ' ') failed:`n$($out -join "`n")" }
  return ($out -join "`n")
}
function Invoke-FirebaseJson([string[]]$FbArgs) {
  $text = Invoke-Firebase ($FbArgs + "--json")
  # npx may print notices before the JSON, and the CLI a progress line after it
  return ($text.Substring($text.IndexOf("{"), $text.LastIndexOf("}") - $text.IndexOf("{") + 1) | ConvertFrom-Json).result
}

# 0. signed in?
$who = Invoke-Firebase @("login:list")
if ($who -notmatch "Logged in as (\S+)") { throw "Not signed in. Run first:  npx -y firebase-tools login" }
Write-Host "Signed in as $($Matches[1])"

New-Item -ItemType Directory -Force $OutDir | Out-Null
# only you can read the folder
icacls $OutDir /inheritance:r /grant:r "$($env:USERNAME):(OI)(CI)F" | Out-Null

# 1. the project
$projects = Invoke-FirebaseJson @("projects:list")
# the project named, when one is; else the one this script made before
$known = $projects | Where-Object { if ($ProjectId) { $_.projectId -eq $ProjectId } else { $_.displayName -eq "Harness Manager push" } } | Select-Object -First 1
if ($known) { $ProjectId = $known.projectId; Write-Host "Project exists: $ProjectId" }
else {
  if (-not $ProjectId) { $ProjectId = "hrm-push-" + -join ((48..57) + (97..122) | Get-Random -Count 6 | ForEach-Object { [char]$_ }) }
  Write-Host "Creating project $ProjectId ..."
  try { Invoke-Firebase @("projects:create", $ProjectId, "--display-name", "Harness Manager push") | Out-Null }
  catch { throw "Could not create the project. If this Google account never used Firebase, open https://console.firebase.google.com once, accept the terms, and run this again.`n$_" }
}
Set-Content (Join-Path $OutDir "project-id.txt") $ProjectId

# 2. the Android app and its google-services.json
$apps = Invoke-FirebaseJson @("apps:list", "ANDROID", "--project", $ProjectId)
$app = $apps | Where-Object { $_.packageName -eq $Package } | Select-Object -First 1
if (-not $app) {
  Write-Host "Creating the Android app $Package ..."
  $app = Invoke-FirebaseJson @("apps:create", "ANDROID", "Harness Manager", "--package-name", $Package, "--project", $ProjectId)
}
$gs = Join-Path $OutDir "google-services.json"
Remove-Item $gs -ErrorAction SilentlyContinue  # the CLI refuses to overwrite it
Invoke-Firebase @("apps:sdkconfig", "ANDROID", $app.appId, "--project", $ProjectId, "--out", $gs) | Out-Null
if ((Get-Content $gs -Raw | ConvertFrom-Json).project_info.project_id -ne $ProjectId) { throw "google-services.json does not name $ProjectId" }
Write-Host "google-services.json saved."

# 3. the service-account key: the CLI cannot make one, so the console does
$fj = Join-Path $OutDir "firebase.json"
if (-not (Test-Path $fj) -and $KeyFile) { $f = Get-Item $KeyFile }
elseif (-not (Test-Path $fj)) {
  $url = "https://console.firebase.google.com/project/$ProjectId/settings/serviceaccounts/adminsdk"
  Write-Host "`nIn the page that opens, press 'Generate new private key', then 'Generate key'. Waiting for the file in Downloads (10 minutes) ..."
  $since = Get-Date
  Start-Process $url
  # the Downloads folder Windows uses, which may have been moved off the profile
  $downloads = (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders" -ErrorAction SilentlyContinue)."{374DE290-123F-4565-9164-39C4925E467B}"
  $downloads = if ($downloads) { [Environment]::ExpandEnvironmentVariables($downloads) } else { Join-Path $HOME "Downloads" }
  $deadline = (Get-Date).AddMinutes(10)
  do {
    Start-Sleep 2
    $f = Get-ChildItem $downloads -Filter "$ProjectId-firebase-adminsdk-*.json" -ErrorAction SilentlyContinue | Where-Object { $_.LastWriteTime -gt $since } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  } until ($f -or (Get-Date) -gt $deadline)
  if (-not $f) { throw "No key arrived in $downloads. Download it from $url, then run this again with -KeyFile <path>." }
}
if (-not (Test-Path $fj)) {
  $k = Get-Content $f.FullName -Raw | ConvertFrom-Json
  if ($k.type -ne "service_account" -or $k.project_id -ne $ProjectId) { throw "$($f.Name) is not a service-account key of $ProjectId" }
  Move-Item $f.FullName $fj
  Write-Host "Service-account key kept as firebase.json (moved out of Downloads)."
} elseif ((Get-Content $fj -Raw | ConvertFrom-Json).project_id -ne $ProjectId) { throw "$fj is a key of another project than $ProjectId; move it away and run this again" }
else { Write-Host "firebase.json exists, kept." }

# 4. the relay's signing key, made once, and its config
$rk = Join-Path $OutDir "relay.key"
if (-not (Test-Path $rk)) {
  $bytes = [byte[]]::new(32); [Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
  Set-Content $rk (($bytes | ForEach-Object { $_.ToString("x2") }) -join "") -NoNewline
  Write-Host "relay.key made. Keep it: phones registered with the relay depend on it."
}
$cfg = Get-Content (Join-Path $PSScriptRoot "config.example.json") -Raw | ConvertFrom-Json
$cfg.fcm_service_account_file = "/etc/hrm-push/firebase.json"
$cfg | ConvertTo-Json | Set-Content (Join-Path $OutDir "config.json")

# 5. the GitHub secrets the Android builds read
if (-not $SkipSecrets) {
  foreach ($r in $Repos) {
    Get-Content $gs -Raw | gh secret set ANDROID_GOOGLE_SERVICES_JSON -R $r
    if ($LASTEXITCODE -ne 0) { throw "gh could not set the secret in $r; sign in with gh auth login and run this again" }
    Write-Host "Secret set in $r"
  }
}

# 6. local phone builds: only where .gitignore keeps the file out of commits
$wt = Join-Path (Split-Path (Split-Path (Split-Path $PSScriptRoot))) "HarnessManager-mobile-wt"
foreach ($d in (Get-ChildItem $wt -Directory -ErrorAction SilentlyContinue)) {
  $target = Join-Path $d.FullName "android\app\google-services.json"
  git -C $d.FullName check-ignore -q "android/app/google-services.json" 2>$null
  if ($LASTEXITCODE -eq 0) { Copy-Item $gs $target -Force; Write-Host "Copied into $($d.Name)" }
}

Write-Host "`nDone. Project: $ProjectId. Files in $OutDir : google-services.json, firebase.json, relay.key, config.json"
Write-Host "Next: deploy the relay with config.json, relay.key and firebase.json as one Secret (deploy/push-relay/README.md)."
