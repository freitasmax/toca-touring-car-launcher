#!/bin/bash
# Separa em publicar/ o que poderia ir a publico: so o que esta na lista abaixo.
# Nao envia nada. Uso: pacote/publicar.sh  (depois de pacote/montar.sh)
set -euo pipefail
cd "$(dirname "$0")/.."
saida=$(cygpath -u "${TOCA_SAIDA:-D:/cmr-ferramentas/saida-toca}")
rm -rf publicar; mkdir -p publicar/codigo publicar/download
cp -r --parents .github .cargo/config.toml Cargo.toml Cargo.lock LICENSE-MIT LICENSE-APACHE \
  README.md README.pt-BR.md COMPILAR.md THIRD_PARTY.md crates vendor pacote pecas publicar/codigo/
printf '/target/\n/terceiros/\n/publicar/\n*.bin\n*.cue\n*.iso\n*.zip\n' > publicar/codigo/.gitignore
cp "$saida/i686-pc-windows-gnu/release/TOCASetup.exe" publicar/download/
cp pacote/NOTAS.md publicar/
(cd publicar/download && sha256sum TOCASetup.exe > SHA256SUMS.txt)
find publicar -type f | wc -l
