# Como compilar

No Windows, com Git Bash. Coloque em uma pasta de ferramentas:

- `env.sh`: põe o `cargo` (Rust 1.95 ou mais novo, com o alvo
  `i686-pc-windows-gnu`) no `PATH`;
- `mingw32/`: MinGW-w64 de 32 bits, com `gcc`, `g++` e `lld`;
- `sdl3/`: `LICENSE.txt` e `dll/SDL3.dll` de 32 bits, da SDL 3.
  O `pacote/montar.sh` confere o código da DLL usada.

Depois, na raiz do projeto, busque o motor e aplique as nossas modificações:

```sh
git clone https://github.com/tijayfly/tocafix terceiros/tocafix
git -C terceiros/tocafix checkout 5f0ec4f649430e2c3a82f7c75c0a755c8324b4d0
git -C terceiros/tocafix apply --ignore-whitespace ../../pecas/tocafix/ajustes.patch
git -C terceiros/tocafix add -N .
```

Baixe as bibliotecas uma vez, com `cargo fetch`, e monte tudo:

```sh
TOCA_FERRAMENTAS=/c/ferramentas TOCA_SAIDA=C:/saida-toca pacote/montar.sh
```

O instalador fica em `TOCA_SAIDA/i686-pc-windows-gnu/release/TOCASetup.exe`.
Testes: `cargo test --target i686-pc-windows-gnu`.
