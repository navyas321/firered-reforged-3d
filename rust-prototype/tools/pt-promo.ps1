# 0.19.0 promo capture S1-S3 in one take (design/PROMO-start.md): Route 25 outside with PIKACHU following, into the Sea Cottage, Bill as CLEFAIRY.
# Needs the c11 pair (exe built from the promo branch, assets of c11-install). Frames land in promo-take\run\promo-frames (outside every repo;
# nothing committed, nothing uploaded). Joining them into a clip needs ffmpeg, which is not installed here: ask before fetching one. ASCII only.
param([string]$Exe = 'C:\Users\navya\Downloads\workspace\firered-build\promo-target\release\firered-native-prototype.exe',
      [string]$Assets = 'C:\Users\navya\Downloads\workspace\firered-build\c11-install\FireRed Reforged 3D')
$FB = 'C:\Users\navya\Downloads\workspace\firered-build'
$env:FR3D_HEAVY_SLOTS = '2'
$env:FR3D_PROMO = '1'
$stamp = (& git -C "$FB\promo-wt" rev-parse HEAD).Trim()
& "$FB\promo-wt\rust-prototype\tools\run-smoke.ps1" -Mode bill-smoke -Arguments @('--bill-smoke', '--actor-scenes', '--field-scripts') -Exe $Exe -Assets $Assets -RunDir "$FB\promo-take" -Name run -Commit $stamp -TimeoutSeconds 1800 2>&1 | Out-String
(Get-ChildItem "$FB\promo-take\run\promo-frames" -Filter *.png -ErrorAction SilentlyContinue | Measure-Object).Count
