-- A conta voltou atrás e o Pix dela ficou no banco: entra na lista para conferir até alguém resolver.
alter table pix_entrou drop constraint pix_entrou_check1;
alter table pix_entrou add constraint pix_visto_por_gente check (visto_em is null or situacao in ('conferir','baixou'));
