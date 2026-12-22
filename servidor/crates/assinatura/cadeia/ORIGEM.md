# Certificados da ICP-Brasil

Só certificados públicos, publicados pelo ITI. Baixados em 22/12/2026.

- Pacote: `http://acraiz.icpbrasil.gov.br/credenciadas/CertificadosAC-ICP-Brasil/ACcompactado.zip`
- Conferido com `hashsha512.txt`, publicado ao lado: começa com `a0700fbd40b36ae4c0c5645590389180`.
- `raizes.pem`: AC Raiz v5 e v12, as duas que a política PAdES AD-RB v1.3 aceita.
- `intermediarias.pem`: tudo que essas duas assinaram e ainda vale. Ficam de fora as cadeias de site (v10 e v11) e as de curva elíptica (v6 e v7).

Impressão SHA-256 das raízes, para conferir com a publicada pelo ITI:

- v5: `CA:A5:3F:C6:09:1C:69:51:88:7C:97:6E:37:8F:6E:F8:9A:A6:37:7C:55:D9:7B:64:75:42:2B:71:ED:7E:9B:17`
- v12: `D8:47:8E:37:CE:19:C6:90:CF:65:73:81:E6:8F:E6:00:E4:E1:A0:42:53:68:30:F0:68:47:E0:3E:55:4C:4B:01`

Autoridade nova aparece de tempos em tempos. Para refazer: baixe o pacote, confira o hash, abra numa pasta e rode `python3 -I cadeia.py pasta-dos-crt .` (precisa de `cryptography`).
