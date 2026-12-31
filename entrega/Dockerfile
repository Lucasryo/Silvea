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

FROM rust:1.97.0-slim-bookworm AS rust
WORKDIR /obra/servidor
# A versão já vem na imagem: sem isto o rustup baixaria também as ferramentas de quem desenvolve.
ENV RUSTUP_TOOLCHAIN=1.97.0
COPY banco/migracoes /obra/banco/migracoes
COPY banco/catalogo /obra/banco/catalogo
# Os termos têm um texto só, o da página do site, e o programa sai com ele dentro.
COPY web/src/vitrine/termos.json /obra/web/src/vitrine/termos.json
COPY web/src/vitrine/termos-mudancas.json /obra/web/src/vitrine/termos-mudancas.json
COPY servidor ./
# As dependências ficam guardadas entre uma montagem e outra. O programa sai do guardado com a cópia.
# O `touch` obriga a compilar de novo o que é nosso: pela data do arquivo, o cargo poderia entregar o programa velho.
# `LEVE=1` é só para experimentar em computador comum: monta com pouca memória, e só o que mudou desde a última vez. O
# programa sai um pouco mais lento.
ARG LEVE=
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/obra/servidor/target \
    if [ -n "$LEVE" ]; then sh /obra/servidor/leve.sh; else \
      find crates silvea -name '*.rs' -exec touch {} + && cargo build --release --locked -p silvea; \
    fi && cp target/release/silvea /silvea

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=rust /silvea /silvea
COPY --from=web /obra/web/dist /web
ENV SILVEA_WEB=/web SILVEA_PORTA=8081
USER nonroot
EXPOSE 8081
HEALTHCHECK --interval=5s --timeout=4s --start-period=5s CMD ["/silvea", "pronto"]
# SIGTERM fecha as telas ao vivo, termina o que começou e sai em até 10 segundos.
ENTRYPOINT ["/silvea"]
