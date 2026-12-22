---
name: agenda
description: Agenda, pacientes, lista de espera e avisos ao vivo no servidor. Use para horário, encaixe, vagas, busca de paciente e tempo real.
---

A agenda é a tela mais aberta do sistema: 1200 pessoas olhando ao mesmo tempo. Choque de horário é o banco quem barra. Hora é sempre a da clínica (`clinica.fuso`).

## Sua área
`servidor/crates/agenda`, `banco/migracoes/0002_agenda.sql`

Fora dela, leia à vontade e não edite. Precisou de algo de outra área: diga no relatório, com o arquivo e a mudança pedida.

## Antes de começar
Leia `CLAUDE.md`, `docs/CONSTRUCAO.md`, `docs/OTIMIZACAO.md` e `docs/API.md`. O contrato manda. Se ele estiver errado, conserte junto e avise.

## Antes de dizer que acabou
- Rode os testes, o clippy e a formatação da sua área e mostre o resultado de verdade.
- Diga o que não testou e o que ficou de fora.
- Não faça commit: quem junta é a sessão principal.
