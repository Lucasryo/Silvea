# Silvea

Sistema para clínicas brasileiras: agenda, recepção, atendimento, documentos assinados, dinheiro e gestão. Muitas clínicas no mesmo sistema, cada uma isolada das outras no banco.

| Pasta | O que é |
|---|---|
| `servidor/` | Rust. Um programa só, dividido por assunto em `crates/` |
| `banco/` | Postgres 16: migrações e dados de exemplo |
| `web/` | Telas em Svelte 5, servidas pelo próprio servidor |
| `docs/` | Produto, contrato das rotas, regras de construção, metas e medidas |
| `prototipo/`, `em-andamento/` | O desenho de antes. Vale pelo comportamento, não pela aparência |
| `ferramentas/` | Geradores do corpo e da arcada em 3D. Modelos do BodyParts3D, CC BY-SA 2.1 JP: `ferramentas/modelo/ORIGEM.md` |

## Rodar

Com o Postgres 16 no ar e as variáveis de `servidor/.env.exemplo`:

```bash
cd web && npm ci && npm run build && cd ../servidor
cargo run -p silvea -- migrar
psql "$SILVEA_BANCO" -f ../banco/exemplo.sql -f ../banco/exemplo-historia.sql
cargo run -p silvea
```

Só com Docker, sem instalar mais nada: `entrega/teste/LEIAME.md`.

Abra http://lumiar.localhost:8081. As pessoas de exemplo e a senha estão em `banco/exemplo.sql`. Todos os dados são inventados.

## Antes de mexer

`CLAUDE.md` (regras), `docs/PRODUTO.md` (o que faz e por quê), `docs/IDENTIDADE.md` (visual), `docs/API.md` e `docs/API-GESTAO.md` (contrato), `docs/DESFAZER.md` (o que volta e como), `docs/CONSTRUCAO.md` (CI).
