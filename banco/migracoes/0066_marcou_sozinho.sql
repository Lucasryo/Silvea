-- A própria pessoa marcou, pelo link. Fica no horário mesmo depois que alguém da equipe confirma ou muda de lugar.
alter table compromissos add column marcou_sozinho boolean not null default false;
