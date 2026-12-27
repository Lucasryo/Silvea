# Origem das skills

São dois grupos: as 36 de auditoria, logo abaixo, e as duas de movimento, no fim.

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

A última coluna já é cobrada em todo envio: não gaste a skill com isso. Regra é de `ferramentas/ci`, rodada por `node ferramentas/ci/confere.mjs`. O resto pede julgamento, e é para isso que a skill serve.

| Vou mexer em | Use | O que já temos | A máquina já cobra |
|---|---|---|---|
| Rota nova ou com id | `authorization-scope`, `error-contract` | `exige`, `App::tx`, `proteger()`, teste de vizinho | trava em toda tabela (`isolamento.rs`); toda rota recusa quem não entrou, o vizinho e quem não tem papel (`muros.rs`); regras "Rota do painel com papel" e "Banco pela clínica" |
| Escrita que duas pessoas fazem juntas | `concurrency`, `idempotency` | `versao` no `where`, `id` de quem cria, regra no banco | todo caminho que grava diz como volta (`cobertura.rs`) |
| Aviso, fila, tempo real | `post-commit-effects`, `external-call-resilience` | `eventos::publica` na transação, fila `saida` | regras "Conversa com serviço de fora" e "Pedido fora do núcleo das telas" |
| Migração | `migration-safety`, `deploy-compatibility` | só acréscimo, `concurrently`, `migra-por-cima.sh` | sobe do zero e por cima; regras "Número da migração" e "Migração com gente usando" |
| Consulta ou lista lenta | `query-plan`, `index-efficiency`, `pagination`, `preload` | `docs/OTIMIZACAO.md`, cursor sem `offset`. Não há ORM: `preload` vale para consulta dentro de laço | carga curta com limite; regra "Consulta que engana" |
| Guardado na memória | `cache-efficiency` | sessão, módulos e clínica no `nucleo` | |
| Dinheiro | `money-types`, `invalid-states`, `rule-owner`, `mutation-coverage` | centavos inteiros, regras puras em `regras.rs` | regra "Dinheiro em número quebrado" |
| Dia, mês, vencimento | `time-calendar` | fuso da clínica | regras "Consulta que engana" e "Dia tirado do aparelho" |
| Dado de paciente, registro, papel | `sensitive-data`, `data-lifecycle` | `nucleo::diario`, `levar.rs`, guarda de anos | tabela de paciente em `levar.rs`; `gitleaks`; regra "HTML montado com texto" |
| Contrato | `api-compatibility`, `api-documentation`, `documentation-drift` | `docs/API*.md` no mesmo commit | regras "Rota no contrato", "Caminho nos documentos", "Comando nos documentos" e "Prova da auditoria" |
| Módulo ou recurso aos poucos | `feature-flag` | `nucleo/src/modulos.rs` e o painel | |
| Tela | `page-accessibility` | `docs/IDENTIDADE.md`, `volta.js`, `responsivo.js`, `robo.js` | `svelte-check` sem aviso; toda tela de toda profissão, no computador e no celular; regras "Cor escrita à mão", "Travessão e emoji", "Janela de criar sem capa" e "Palavra de médico" |
| Teste | `test`, `mocking`, `flaky-test`, `test-performance` | Postgres de verdade pela `apoio::Banca` | |
| CI, entrega, cópia, defeito no ar | `ci-efficiency`, `operability`, `disaster-recovery` | `ensaio.yml`, alertas do painel, `entrega/` | ensaio da produção; regra "Travas da esteira" |
| Limpeza | `duplication`, `dead-code`, `yagni`, `domain-language` | clippy sem aviso, `npm run check` | clippy sem aviso, `npm run check` |

Todos os nomes levam `-audit` no fim.

## As duas de movimento
`d3motion-updated` e `showcase-motion` foram mandadas pelo cliente em 27/12/2026, para o site e a divulgação. Entraram como vieram, lidas inteiras: são só texto, nada roda sozinho. Vieram sem autor e sem licença, e a segunda cita um guia de coreografia que não veio junto.

| Quando | Use | O que tirar dela |
|---|---|---|
| Cena do site em que se mexe, demonstração com a mão andando | `d3motion-updated` | os testes da troca, do congelar e do conjunto; a palavra que rola no próprio espaço; interromper no meio sem pulo |
| Peça para divulgar, feita das telas do sistema | `showcase-motion` | uma ligação visual entre as cenas, primeiro quadro que se entende parado |

O que não vale aqui: as cores que elas sugerem (coral, menta, verde), serifa em itálico e a curva delas. Mandam `docs/IDENTIDADE.md` e a curva única. Nada se repete sozinho por mais de cinco segundos sem botão de parar, e quem pede menos movimento vê a cena parada.

## O que ficou de fora
- Elixir, produto e tudo que só serve a eles; GraphQL, metaprogramação e tradução, porque a Silvea fala só português.
- `audit-tree`: abre muitos agentes pelo Codex. `install-code-rules`: escreve regra para agente. `agent-text-audit`: lê as conversas guardadas da máquina e roda agentes por fora.
- As de estilo de código (SOLID, KISS, Demeter e parecidas): custam contexto em toda conversa e repetem o que o clippy e as nossas regras já cobram.
