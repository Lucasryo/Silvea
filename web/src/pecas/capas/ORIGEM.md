# De onde vêm as fotos dos pop-outs

São recortes de panoramas do Poly Haven, https://polyhaven.com, em CC0 1.0 (domínio público): uso comercial livre, sem pedir e sem crédito obrigatório. Licença em https://polyhaven.com/license, conferida em 25/12/2026.

| Foto | Panorama | Assunto |
|---|---|---|
| `mar.avif` | https://polyhaven.com/a/umhlanga_sunrise | Agenda |
| `lago.avif` | https://polyhaven.com/a/lakeside_sunrise | Pessoas e celular |
| `luz.avif` | https://polyhaven.com/a/simons_town_rocks | Documentos e assinatura |
| `praia.avif` | https://polyhaven.com/a/fish_hoek_beach | Dinheiro |
| `serra.avif` | https://polyhaven.com/a/qwantani_dusk_2 | Regras e números |
| `nuvem.avif` | https://polyhaven.com/a/minedump_flats | Avisos, arquivos e aparelhos |

As miniaturas em cima da foto são desenho nosso, em `Capa.svelte`. Refazer as fotos: baixar os seis panoramas em JPG numa pasta e rodar `python -I ferramentas/capas.py PASTA`.

Os fundos do Assistente, em `web/src/assistente/fundos`, são os mesmos seis lugares com a lente mais aberta, feitos pelo mesmo comando.

As capas dos e-mails, em `web/public/correio`, usam os fundos do Assistente, com a cena desenhada por `ferramentas/correio.js`.
