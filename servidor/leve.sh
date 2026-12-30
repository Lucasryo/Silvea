#!/bin/sh
# A montagem leve do entrega/Dockerfile, para experimentar no próprio computador. Roda dentro dela, nunca solta.
# Guarda uma cópia do código e troca nela só o arquivo que mudou por dentro: assim o cargo compila só o que mudou.
set -eu
guarda=/obra/servidor/target/leve
mkdir -p "$guarda"
cd /obra
lista() { find banco servidor web -path servidor/target -prune -o -type f -print; }
lista | while IFS= read -r f; do
  cmp -s "$f" "$guarda/$f" && continue
  mkdir -p "$guarda/$(dirname "$f")"
  cat "$f" > "$guarda/$f"
  echo "mudou: $f"
  # As migrações entram no programa por este arquivo, e o cargo não percebe uma nova.
  case "$f" in banco/migracoes/*) touch "$guarda/migrou" ;; esac
done
cd "$guarda"
lista | while IFS= read -r f; do [ -e "/obra/$f" ] || rm -- "$f"; done
if [ -e migrou ]; then touch servidor/crates/nucleo/src/banco.rs; fi
cd servidor
export CARGO_TARGET_DIR=/obra/servidor/target CARGO_INCREMENTAL=1 CARGO_BUILD_JOBS=2
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
cargo build --release --locked -p silvea
rm -f ../migrou
