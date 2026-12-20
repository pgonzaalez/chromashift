param(
  [string]$Version = ""
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($Version)) {
  $cargo = Get-Content -Path "Cargo.toml" -Raw
  if ($cargo -match '(?m)^version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
  } else {
    throw "Unable to read the package version from Cargo.toml"
  }
}

function Find-MakeNsis {
  $command = Get-Command makensis -ErrorAction SilentlyContinue
  if ($command -and $command.Source) {
    return $command.Source
  }

  $candidates = @(
    (Join-Path ${env:ProgramFiles(x86)} "NSIS\makensis.exe"),
    (Join-Path $env:ProgramFiles "NSIS\makensis.exe")
  )
  if ($env:ChocolateyInstall) {
    $candidates += (Join-Path $env:ChocolateyInstall "bin\makensis.exe")
  }

  foreach ($candidate in $candidates) {
    if ($candidate -and (Test-Path $candidate)) {
      return $candidate
    }
  }
  return $null
}

$makensis = Find-MakeNsis
if (-not $makensis) {
  Write-Host "NSIS was not found on PATH or in the usual install directories. Installing with Chocolatey."
  choco install nsis --no-progress -y
  if ($LASTEXITCODE -ne 0) {
    throw "Chocolatey failed to install NSIS (exit $LASTEXITCODE)"
  }
  $makensis = Find-MakeNsis
}

if (-not $makensis) {
  throw "makensis.exe was not found after installing NSIS"
}

Write-Host "Using makensis at $makensis"
& $makensis /VERSION
if ($LASTEXITCODE -ne 0) {
  throw "makensis /VERSION failed with exit $LASTEXITCODE"
}

New-Item -ItemType Directory -Force -Path dist | Out-Null
& $makensis "/DVERSION=$Version" "packaging\chromashift.nsi"
if ($LASTEXITCODE -ne 0) {
  throw "makensis failed with exit $LASTEXITCODE"
}

$installer = "dist\ChromaShift_${Version}_x64-setup.exe"
if (-not (Test-Path $installer)) {
  throw "Installer was not produced at $installer"
}

Write-Host "Produced $installer"
