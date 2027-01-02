# syntax=docker/dockerfile:1
# Uma imagem só: o programa e as telas prontas, sem código, sem compilador e sem terminal.
# Montar na raiz do repositório: docker build -f entrega/Dockerfile -t silvea .

FROM node:22-bookworm-slim AS web
WORKDIR /obra/web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY ferramentas/modelo /obra/ferramentas/modelo
COPY web ./
RUN npm run build

# Só o que decide as dependências: os manifestos, com o código esvaziado. Mudou uma linha de código, esta etapa sai
# igual, e a de baixo vem pronta do guardado. Um `cache mount` não serve aqui: o guardado do GitHub não o leva.
FROM rust:1.97.0-slim-bookworm AS manifestos
WORKDIR /magro
COPY servidor ./
RUN find . -type f ! -name Cargo.toml ! -name Cargo.lock ! -path './.cargo/*' \
      ! -path '*/src/lib.rs' ! -path '*/src/main.rs' ! -name build.rs ! -path '*/tests/*/main.rs' -delete && \
    find . -type d -empty -delete && \
    find . -name lib.rs -exec truncate -s 0 {} + && \
    find . \( -name main.rs -o -name build.rs \) -exec sh -c 'for f; do echo "fn main() { }" >"$f"; done' _ {} +

FROM rust:1.97.0-slim-bookworm AS deps
WORKDIR /obra/servidor
# A versão já vem na imagem: sem isto o rustup baixaria também as ferramentas de quem desenvolve.
ENV RUSTUP_TOOLCHAIN=1.97.0
ARG LEVE=
# O que vai para o ar sai com estes três valores. O ensaio dos ramos troca, para montar mais depressa.
ARG LTO=thin
ARG PEDACOS=1
ARG NOSSO=3
ENV CARGO_PROFILE_RELEASE_LTO=$LTO CARGO_PROFILE_RELEASE_CODEGEN_UNITS=$PEDACOS
COPY --from=manifestos /magro ./
# A montagem leve tem o guardado dela, logo abaixo.
RUN [ -n "$LEVE" ] || cargo build --release --locked -p silvea

FROM deps AS rust
COPY banco/migracoes /obra/banco/migracoes
COPY banco/catalogo /obra/banco/catalogo
# Os termos têm um texto só, o da página do site, e o programa sai com ele dentro.
COPY web/src/vitrine/termos.json /obra/web/src/vitrine/termos.json
COPY web/src/vitrine/termos-mudancas.json /obra/web/src/vitrine/termos-mudancas.json
COPY web/src/acesso/senhas-comuns.json /obra/web/src/acesso/senhas-comuns.json
# A leitura da receita na tela e no servidor sai das mesmas palavras.
COPY web/src/receita/cobre.json /obra/web/src/receita/cobre.json
COPY web/src/receita/nomes.ts /obra/web/src/receita/nomes.ts
COPY servidor ./
# O `touch` obriga a compilar de novo o que é nosso: pela data do arquivo, o cargo poderia entregar o programa vazio da
# etapa de cima.
RUN [ -n "$LEVE" ] || { find crates silvea -name '*.rs' -exec touch {} + && \
      cargo build --release --locked -p silvea $(for c in crates/* silvea; do echo "--config profile.release.package.${c##*/}.opt-level=$NOSSO"; done) && \
      cp target/release/silvea /silvea; }
# `LEVE=1` é só para experimentar em computador comum: monta com pouca memória, e só o que mudou desde a última vez. O
# programa sai um pouco mais lento.
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/obra/servidor/target \
    [ -z "$LEVE" ] || { sh /obra/servidor/leve.sh && cp target/release/silvea /silvea; }

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=rust /silvea /silvea
COPY --from=web /obra/web/dist /web
ENV SILVEA_WEB=/web SILVEA_PORTA=8081
USER nonroot
EXPOSE 8081
HEALTHCHECK --interval=5s --timeout=4s --start-period=5s CMD ["/silvea", "pronto"]
# SIGTERM fecha as telas ao vivo, termina o que começou e sai em até 10 segundos.
ENTRYPOINT ["/silvea"]
