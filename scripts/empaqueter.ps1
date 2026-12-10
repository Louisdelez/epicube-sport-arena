# Compile Epicube Sport Arena et rassemble une version prête à distribuer pour Windows.
# Résultat : dist\epicube-sport-arena-windows-x86_64\ et l'archive .zip du même nom.
# Il faut Rust (https://rustup.rs) et les outils de compilation C++ de Visual Studio.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$name = "epicube-sport-arena-windows-x86_64"
$out = Join-Path "dist" $name

cargo build --release -p epicube-sport-arena -p epicube-sport-arena-server
if ($LASTEXITCODE -ne 0) { throw "La compilation a échoué." }
# Un Windows neuf n'a pas le runtime Visual C++ : les exécutables ne doivent pas en dépendre.
foreach ($exe in "target\release\epicube-sport-arena.exe", "target\release\epicube-sport-arena-server.exe") {
    if (Select-String -Path $exe -Pattern "VCRUNTIME140" -SimpleMatch -Quiet) { throw "$exe dépend de VCRUNTIME140.dll" }
}

if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item "target\release\epicube-sport-arena.exe", "target\release\epicube-sport-arena-server.exe" $out
Copy-Item "LICENSE" (Join-Path $out "LICENSE.txt")
@"
Epicube Sport Arena

Lancer le jeu : double-cliquer sur epicube-sport-arena.exe.

L'écran titre propose un match contre le bot, le jeu libre, et les parties en réseau
(héberger ou rejoindre). Les parties en réseau utilisent le port UDP 47800 : Windows peut
demander d'autoriser le jeu dans le pare-feu.

Serveur dédié (facultatif), dans un terminal :
    epicube-sport-arena-server.exe --port 47800

Il faut une carte graphique compatible Vulkan ou DirectX 12, avec des pilotes à jour.
"@ | Set-Content -Encoding UTF8 (Join-Path $out "LISEZ-MOI.txt")

$zip = Join-Path "dist" "$name.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path $out -DestinationPath $zip
Write-Host "Prêt : $out et $zip"
