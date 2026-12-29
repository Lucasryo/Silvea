-- O título de um incidente que o sistema abriu fala com a equipe. O da página de situação é outro, escrito por quem conta.

alter table plataforma_incidentes add titulo_publico text check (length(titulo_publico) between 3 and 120);
