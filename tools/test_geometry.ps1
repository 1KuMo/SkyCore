$ErrorActionPreference = 'Stop'
& py -3 (Join-Path $PSScriptRoot 'test_geometry.py') @args
exit $LASTEXITCODE
