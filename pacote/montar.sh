#!/bin/bash
# Compila o motor, as pecas, o launcher e o instalador com tudo dentro.
# Uso: pacote/montar.sh  (ferramentas em COMPILAR.md; saida em $CARGO_TARGET_DIR/pacote)
set -euo pipefail
cd "$(dirname "$0")/.."
ferramentas=$(cygpath -u "${TOCA_FERRAMENTAS:-/d/cmr-ferramentas}")
source "$ferramentas/env.sh"
export PATH=$ferramentas/mingw32/bin:$PATH CARGO_TARGET_DIR=${TOCA_SAIDA:-D:/cmr-ferramentas/saida-toca}
motor=terceiros/tocafix sdl=$ferramentas/sdl3
out=$(cygpath -u "$CARGO_TARGET_DIR")/pacote obj=$(cygpath -u "$CARGO_TARGET_DIR")/obj
rm -rf "$out"; mkdir -p "$out/game" "$out/licencas" "$obj"

echo '2aee8bc9b9dc' | grep -qx "$(sha256sum "$sdl/dll/SDL3.dll" | cut -c1-12)" || { echo 'SDL3.dll inesperada'; exit 1; }
# As alteracoes do motor tem de estar guardadas em pecas/.
(cd $motor && git diff --ignore-space-at-eol 2>/dev/null) | cmp - pecas/tocafix/ajustes.patch

(cd $motor && ls runtime/*.cpp runtime/emu/*.cpp) | xargs -P 6 -I{} sh -c '
  g++ -std=c++17 -O2 -w -DUNICODE -D_UNICODE -DWIN32_LEAN_AND_MEAN -c "$1/$2" -o "$3/$(echo "$2" | tr / _).o"' _ $motor {} "$obj"
g++ -static -s -shared -o "$out/game/ddraw.dll" "$obj"/*.cpp.o $motor/runtime/tocafix-mingw.def \
  -lwinmm -lgdi32 -lwindowscodecs -lole32 -ld3d11 -ldxgi -luuid -ldxguid
gcc -O2 -s -shared -static -o "$out/game/dplayx.dll" pecas/dplayx/dplayx.c pecas/dplayx/dplayx.def
g++ -O2 -municode -static -s -o "$out/converter.exe" pecas/videos/converter.cpp \
  -lvfw32 -lole32 -loleaut32 -lwindowscodecs -luuid
cp "$sdl/dll/SDL3.dll" "$out/game/"
cp "$sdl/LICENSE.txt" "$out/licencas/SDL3.txt"
cp $motor/LICENSE "$out/licencas/tocafix.txt"
cp pacote/Barlow-OFL.txt pacote/MinGW-w64.txt LICENSE-MIT LICENSE-APACHE THIRD_PARTY.md "$out/licencas/"
perl pacote/licencas.pl "$out/licencas/bibliotecas-rust.txt"

cargo build --offline --release --target i686-pc-windows-gnu -p toca-launcher
cp "$CARGO_TARGET_DIR/i686-pc-windows-gnu/release/TOCALauncher.exe" "$out/Jogar TOCA.exe"
TOCA_PAYLOAD=$(cygpath -m "$out") cargo build --offline --release --target i686-pc-windows-gnu -p toca-setup
ls -la "$CARGO_TARGET_DIR/i686-pc-windows-gnu/release/TOCASetup.exe"
