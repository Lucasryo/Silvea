# De onde vêm as fotos das profissões

Uma foto por profissão, em pé, no menu do site, em Outras profissões, na página de cada uma e na abertura. São do Pexels: uso comercial livre, com mudança permitida e sem crédito obrigatório. Licença em https://www.pexels.com/license/, lida em 27/12/2026. As pessoas são de banco de imagem: não são clientes nem pacientes, e o site não diz que são.

| Foto | Página |
|---|---|
| `medica` | https://www.pexels.com/photo/5215012/ |
| `odonto` | https://www.pexels.com/photo/7298650/ |
| `veterinaria` | https://www.pexels.com/photo/12354149/ |
| `nutricao` | https://www.pexels.com/photo/40728713/ |
| `psicologia` | https://www.pexels.com/photo/29438576/ |
| `fisioterapia` | https://www.pexels.com/photo/4506107/ |
| `fono` | https://www.pexels.com/photo/734169/ |
| `terapia_ocupacional` | https://www.pexels.com/photo/8504533/ |
| `estetica` | https://www.pexels.com/photo/3865570/ |
| `podologia` | https://www.pexels.com/photo/2998999/ |

O que mudou: corte, luz e cor. Na de fono, o céu lilás voltou ao azul. A quadrada, `-cartao-160` a `-cartao-480`, é a mesma foto cortada no foco de `foco.json`, para os cartões da abertura e o menu do site.

Refazer: baixar os dez originais numa pasta, um `<número>.jpg` por foto, e rodar `python -I ferramentas/vitrine_oficios.py PASTA`. Mudou o foco, rode de novo: a quadrada já sai cortada nele.
