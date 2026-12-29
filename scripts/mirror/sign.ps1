param([Parameter(Mandatory)][string]$Tag, [string]$Folder='out')
$ErrorActionPreference='Stop'
if ($Tag -cnotmatch '^v[0-9]+\.[0-9]+\.[0-9]+$') {throw 'Expected stable version tag'}
$key=[Security.Cryptography.ECDsa]::Create()
try {
    $read=0
    $key.ImportPkcs8PrivateKey([Convert]::FromBase64String($env:SMOOTH_U_UPDATE_SIGNING_KEY),[ref]$read)
    $q=$key.ExportParameters($false).Q
    $public=[Convert]::ToHexString([byte[]]($q.X+$q.Y))
    if ($public -cne (Get-Content "$PSScriptRoot/update-key.hex" -Raw).Trim()) {throw 'Unexpected release key'}
    $file=Get-Item -LiteralPath "$Folder/Smooth-U.exe"
    $payload=[ordered]@{
        repo='Walifun/Smooth-U'
        tag=$Tag
        size=$file.Length
        sha256=(Get-FileHash -LiteralPath $file.FullName).Hash.ToLowerInvariant()
        notes=[IO.File]::ReadAllText((Resolve-Path "$Folder/notes.md").Path)
    } | ConvertTo-Json -Compress
    $signature=$key.SignData([Text.Encoding]::UTF8.GetBytes($payload),[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.DSASignatureFormat]::IeeeP1363FixedFieldConcatenation)
    [ordered]@{payload=$payload;signature=[Convert]::ToHexString($signature)} | ConvertTo-Json -Compress | Set-Content -LiteralPath "$Folder/update.json" -Encoding utf8NoBOM
} finally { $key.Dispose() }
