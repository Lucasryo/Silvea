# Silvea

Sistema white label para clínicas. Esta fase é o protótipo clicável: 31 telas, dados fictícios, nada é salvo.

## O sistema

Em construção: servidor em Rust (`servidor/`), banco Postgres (`banco/`) e telas (`web/`). Comece por `docs/ARQUITETURA.md` e `docs/CONSTRUCAO.md`.

## Ver as telas

```
python -m http.server 8080
```

Abra http://localhost:8080. Abrir o arquivo direto, sem servidor, não funciona.

## O que tem aqui

- `prototipo/`: as telas (`.dc.html`), os componentes compartilhados e `canvas.json`, que posiciona tudo na prancha.
- `em-andamento/`: versões novas de cinco telas, com mais pop-outs, paradas no meio e ainda sem revisão.
- `ferramentas/`: geradores do corpo e da arcada em 3D e captura de tela. Os dois modelos vêm do BodyParts3D (CC BY-SA 2.1 JP), veja `ferramentas/modelo/ORIGEM.md`.
- `CLAUDE.md`: regras do projeto, design system e próximos passos.
