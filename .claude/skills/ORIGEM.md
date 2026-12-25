# Origem das skills de auditoria

As 36 pastas `*-audit` vêm de https://github.com/gkpacker/skills, licença MIT (em `LICENSE`, ao lado), commit `3085772a6a12e4dbc77be0cada93de330f64f6f7`, copiadas em 25/12/2026. Cada arquivo foi lido inteiro antes de entrar.

O que mudou na cópia: saíram as notas de Elixir e o `agents/openai.yaml`; os links para o que não veio viraram só o nome. Em `apoio/` ficam dois textos que várias usam: a refatoração segura e o jeito de medir. `duplication-audit/scripts/blocks.py` só lê arquivos e imprime.

## Como valem aqui
- `CLAUDE.md` e `docs/CONSTRUCAO.md` mandam. Onde uma skill disser outra coisa, vale a nossa regra.
- Elas são para relatório. Só se mexe no código quando alguém pediu o conserto.
- Achado conta com prova: teste que falha hoje ou passo a passo repetido. O resto é suspeita, em lista separada.
- Falha de segurança aberta não se escreve no repositório, que é público.
- `domain-language-audit` quer gravar um glossário. Aqui as palavras moram em `web/src/areas/palavras.svelte.ts` e nas decisões do `CLAUDE.md`: peça só o relatório.
- Nome de skill citado sem pasta aqui (`runtime-query-audit`, `audit-tree` e outros) ficou de fora de propósito.

## Qual usar quando

| Vou mexer em | Use | O que já temos |
|---|---|---|
| Rota nova ou com id | `authorization-scope`, `error-contract` | `exige`, `App::tx`, `proteger()`, teste de vizinho |
| Escrita que duas pessoas fazem juntas | `concurrency`, `idempotency` | `versao` no `where`, `id` de quem cria, regra no banco |
| Aviso, fila, tempo real | `post-commit-effects`, `external-call-resilience` | `eventos::publica` na transação, fila `saida` |
| Migração | `migration-safety`, `deploy-compatibility` | só acréscimo, `concurrently`, `migra-por-cima.sh` |
| Consulta ou lista lenta | `query-plan`, `index-efficiency`, `pagination`, `preload` | `docs/OTIMIZACAO.md`, cursor sem `offset`. Não há ORM: `preload` vale para consulta dentro de laço |
| Guardado na memória | `cache-efficiency` | sessão, módulos e clínica no `nucleo` |
| Dinheiro | `money-types`, `invalid-states`, `rule-owner`, `mutation-coverage` | centavos inteiros, regras puras em `regras.rs` |
| Dia, mês, vencimento | `time-calendar` | fuso da clínica |
| Dado de paciente, registro, papel | `sensitive-data`, `data-lifecycle` | `nucleo::diario`, `levar.rs`, guarda de anos |
| Contrato | `api-compatibility`, `api-documentation`, `documentation-drift` | `docs/API*.md` no mesmo commit |
| Módulo ou recurso aos poucos | `feature-flag` | `nucleo/src/modulos.rs` e o painel |
| Tela | `page-accessibility` | `docs/IDENTIDADE.md`, `volta.js`, `responsivo.js`, `robo.js` |
| Teste | `test`, `mocking`, `flaky-test`, `test-performance` | Postgres de verdade pela `apoio::Banca` |
| CI, entrega, cópia, defeito no ar | `ci-efficiency`, `operability`, `disaster-recovery` | `ensaio.yml`, alertas do painel, `entrega/` |
| Limpeza | `duplication`, `dead-code`, `yagni`, `domain-language` | clippy sem aviso, `npm run check` |

Todos os nomes levam `-audit` no fim.

## O que ficou de fora
- Elixir, produto e tudo que só serve a eles; GraphQL, metaprogramação e tradução, porque a Silvea fala só português.
- `audit-tree`: abre muitos agentes pelo Codex. `install-code-rules`: escreve regra para agente. `agent-text-audit`: lê as conversas guardadas da máquina e roda agentes por fora.
- As de estilo de código (SOLID, KISS, Demeter e parecidas): custam contexto em toda conversa e repetem o que o clippy e as nossas regras já cobram.
