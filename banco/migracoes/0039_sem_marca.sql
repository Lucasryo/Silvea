-- A clínica não tem mais logo, cor nem selo: tela e papel levam a marca Silvea. Ficam os dados que a norma pede no
-- papel. O telefone mora em `clinica_ficha`, com o resto do cadastro.
alter table clinicas drop column cor, drop column suave, drop column logo, drop column selo;
revoke update on clinicas from silvea_app;
grant update (nome, subtitulo, endereco, cnpj, cnes, versao) on clinicas to silvea_app;
