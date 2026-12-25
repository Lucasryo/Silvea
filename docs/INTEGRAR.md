# Ligar um sistema à Silvea

Para quem vai programar. O contrato inteiro, para máquina, está em `GET /api/v1/aberta/openapi.json`, no endereço da clínica, sem chave. Ele nasce do mesmo lugar que as rotas, então não envelhece.

Há dois caminhos, e muita coisa usa os dois:
- **Perguntar:** o seu sistema chama a Silvea com uma chave.
- **Ficar sabendo:** a Silvea chama o seu sistema com um aviso assinado.

Prontuário, alergia, receita, exame, motivo da consulta e o texto da opinião nunca saem, com chave nenhuma.

## 1. A chave
Quem cuida da clínica cria em **Ligações, Chaves**, marca o que ela pode e copia o texto, que aparece uma vez. Guarde fora do código. Vazou: corte na mesma tela, e ela para na hora.

Peça só o que vai usar. `pacientes.ler` mostra nome, telefone e documento de todo mundo; sem ele, a agenda traz só o número do paciente.

```sh
export SILVEA=https://suaclinica.silvea.app/api/v1
export CHAVE=slc_...
```

```sh
curl -s "$SILVEA/aberta" -H "Authorization: Bearer $CHAVE"
```

```json
{"clinica": "Clínica Lumiar", "fuso": "America/Sao_Paulo", "chave": "Robô do site", "alcance": ["agenda.ler", "agenda.marcar"], "expira_em": "2027-03-21T13:20:00Z"}
```

## 2. Marcar um horário
Primeiro, o que dá para marcar e com quem. Depois, um horário da lista, do jeito que veio. Quem não tem cadastro ganha um com o nome e o telefone.

```python
import json, os, urllib.request, uuid
from datetime import date, timedelta

def pede(metodo, rota, corpo=None, marca=None):
    cabeca = {"Authorization": "Bearer " + os.environ["CHAVE"], "Content-Type": "application/json"}
    if marca:
        cabeca["Idempotency-Key"] = marca
    dados = json.dumps(corpo).encode() if corpo is not None else None
    p = urllib.request.Request(os.environ["SILVEA"] + rota, dados, cabeca, method=metodo)
    with urllib.request.urlopen(p, timeout=20) as r:
        return json.load(r)

tipo = next(t for t in pede("GET", "/aberta/tipos")["itens"] if t["marca_por_fora"])
de, ate = date.today() + timedelta(days=1), date.today() + timedelta(days=14)
livres = pede("GET", f"/aberta/horarios?tipo_id={tipo['id']}&de={de}&ate={ate}")["itens"]
vaga = livres[0]

# A mesma marca em toda tentativa deste pedido: se a rede cair no meio, repetir não marca duas vezes.
marca = str(uuid.uuid4())
horario = pede("POST", "/aberta/agenda", {
    "paciente": {"nome": "Caio Prado", "telefone": "(11) 98888-0007"},
    "tipo_id": tipo["id"],
    "profissional_id": vaga["profissional_id"],
    "comeca_em": vaga["comeca_em"],
}, marca)
print(horario["id"], horario["situacao"])

print(pede("POST", f"/aberta/agenda/{horario['id']}/confirmar")["situacao"])
print(pede("POST", f"/aberta/agenda/{horario['id']}/desmarcar", {"motivo": "Teste da ligação"})["situacao"])
```

`409 horario_ocupado` é normal: alguém marcou antes. Peça os horários de novo e ofereça outro.

## 3. Trazer alguém interessado
O contato do site ou do anúncio cai na lista de novos contatos. Mande telefone ou e-mail.

```sh
curl -s "$SILVEA/aberta/contatos" -H "Authorization: Bearer $CHAVE" -H "Content-Type: application/json" \
  -d '{"nome": "Rosa Lima", "telefone": "11977770001", "origem": "Site", "mensagem": "Quero saber dos horários de sábado"}'
```

## 4. Acompanhar o que mudou
Melhor com avisos, no próximo item. Se o seu sistema não pode receber chamadas, pergunte de tempos em tempos. Guarde a hora em que começou a perguntar, e use essa hora na próxima vez.

```sh
DESDE=$(date -u -d '10 minutes ago' +%Y-%m-%dT%H:%M:%SZ)
curl -s "$SILVEA/aberta/agenda?mudou_desde=$DESDE" -H "Authorization: Bearer $CHAVE"
```

Vale até 7 dias para trás. `{"id": "...", "tirado": true}` é horário que deixou de existir: apague aí também. Com mais de cem itens vem um `cursor`: mande de volta até ele vir nulo.

## 5. Receber avisos
Em **Ligações, Avisos**, cole o endereço do seu sistema, com https, e escolha do que quer saber. O segredo (`whsec_...`) aparece uma vez.

Chega um `POST` assim:

```
webhook-id: 0197f2c0-4a11-7c3e-9b1e-5d1f0c2a7b10
webhook-timestamp: 1782048000
webhook-signature: v1,tZ1I4/hDygAJgO5TYxiSd6Sd0kDW6hPenDe+bTa3Kkw=

{"data":{"comeca_em":"2026-12-22T12:00:00+00:00","horario_id":"...","paciente_id":"...","profissional_id":"...","situacao":"marcado","termina_em":"2026-12-22T12:45:00+00:00","tipo_id":"..."},"timestamp":"2026-12-21T13:20:00Z","type":"horario.marcado"}
```

O que o seu lado faz, nesta ordem:
1. **Confere a assinatura** com o corpo como veio, antes de ler o JSON. Pode haver mais de uma, separadas por espaço: basta uma bater. É assim no dia em que o segredo é trocado.
2. **Recusa hora velha**, de mais de 5 minutos.
3. **Guarda o `webhook-id`.** Já viu esse número: responde 200 e não faz de novo.
4. **Responde 200 na hora**, em até 10 segundos, e trabalha depois.

É o padrão [Standard Webhooks](https://www.standardwebhooks.com), com biblioteca pronta em várias linguagens. Sem biblioteca, em Python:

```python
import base64, hashlib, hmac, json, os, time
from http.server import BaseHTTPRequestHandler, HTTPServer

SEGREDO = os.environ["SEGREDO"]
vistos = set()  # em produção, uma tabela

def confere(segredo, cabeca, corpo, agora=None):
    ident, hora = cabeca.get("webhook-id", ""), cabeca.get("webhook-timestamp", "")
    if not hora.isdigit() or abs((agora or time.time()) - int(hora)) > 300:
        return False
    chave = base64.b64decode(segredo.removeprefix("whsec_"))
    conta = hmac.new(chave, f"{ident}.{hora}.".encode() + corpo, hashlib.sha256).digest()
    certa = "v1," + base64.b64encode(conta).decode()
    return any(hmac.compare_digest(certa, s) for s in cabeca.get("webhook-signature", "").split(" "))

class Recebe(BaseHTTPRequestHandler):
    def do_POST(self):
        corpo = self.rfile.read(int(self.headers.get("content-length", 0)))
        certo = confere(SEGREDO, self.headers, corpo)
        self.send_response(200 if certo else 401)
        self.end_headers()
        ident = self.headers.get("webhook-id")
        if certo and ident not in vistos:
            vistos.add(ident)
            aviso = json.loads(corpo)
            print(aviso["type"], aviso["data"], flush=True)

if __name__ == "__main__":
    HTTPServer(("", int(os.environ.get("PORTA", "9000"))), Recebe).serve_forever()
```

Em Node:

```js
const { createHmac, timingSafeEqual } = require('node:crypto');

function confere(segredo, cabeca, corpo, agora = Date.now() / 1000) {
  const id = cabeca['webhook-id'], hora = cabeca['webhook-timestamp'];
  if (!/^\d+$/.test(hora ?? '') || Math.abs(agora - Number(hora)) > 300) return false;
  const chave = Buffer.from(segredo.replace(/^whsec_/, ''), 'base64');
  const certa = Buffer.from('v1,' + createHmac('sha256', chave).update(`${id}.${hora}.`).update(corpo).digest('base64'));
  return (cabeca['webhook-signature'] ?? '').split(' ').some((s) => {
    const veio = Buffer.from(s);
    return veio.length === certa.length && timingSafeEqual(veio, certa);
  });
}
module.exports = { confere };
```

`corpo` é o que veio pela rede, em bytes. No Express, use `express.raw({ type: 'application/json' })` nessa rota: o JSON lido e escrito de novo não dá a mesma conta.

Para provar a sua conta sem esperar aviso, o exemplo publicado na especificação:

| | |
|---|---|
| Segredo | `whsec_C2FVsBQIhrscChlQIMV+b5sSYspob7oD` |
| `webhook-id` | `msg_27UH4WbU6Z5A5EzD8u03UvzRbpk` |
| `webhook-timestamp` | `1649367553` |
| Corpo | `{"email":"test@example.com","username":"test_user"}` |
| Assinatura | `v1,tZ1I4/hDygAJgO5TYxiSd6Sd0kDW6hPenDe+bTa3Kkw=` |

### O que esperar da fila
- O aviso sai uns 10 segundos depois da mudança. É o tempo de a pessoa desfazer um engano sem você ficar sabendo dele.
- Desfizeram depois disso: vem o evento contrário com `"desfeito": true`. Quando não há contrário, ou você não o escuta, vem `aviso.desfeito` com `aviso`, o `webhook-id` que deixou de valer. Trate esse tipo sempre.
- Os avisos podem chegar fora de ordem. Vale a hora em `timestamp`, ou leia o horário de novo.
- Não respondeu com 200 a 299: tenta de novo em 5 s, 5 min, 30 min, 2 h, 5 h, 10 h e 24 h, com o mesmo `webhook-id`. Desvio (301, 302) conta como falha.
- Precisa de tempo: responda 503 com `retry-after`. Não quer mais receber: responda 410, e a Silvea desliga.
- Cinco dias só com falha, o aviso desliga e a clínica é avisada. Em **Ligações, Avisos** dá para reenviar o que falhou.
- O botão **Testar** manda `aviso.teste`, assinado como os outros.

O que cada evento leva em `data` está em `docs/API-LIGACOES.md`.

## 6. Limites e erros
- 60 pedidos por minuto por chave, e um teto por dia, do plano da clínica. `x-restam-hoje` diz quanto falta. No 429, espere o que `retry-after` mandar.
- O erro vem sempre em `{"erro": {"codigo": "...", "mensagem": "..."}}`. Decida pelo `codigo`, que não muda. A `mensagem` é para gente ler.
- 401: a chave venceu, foi cortada ou é de outra clínica. 403: falta alcance, ou a clínica não usa o módulo. 503: tente mais tarde.
- Campo que não existe é erro 422, e não silêncio. Assim um nome digitado errado aparece no primeiro teste.
- Mudar um cadastro pede a `versao` que você leu. `409 versao_antiga` quer dizer que alguém mudou antes: leia de novo.
- Horas em RFC 3339, com fuso. Dias em `AAAA-MM-DD`. Dinheiro em centavos.

## 7. Sem programar
n8n, Make e Zapier fazem as duas pontas: um passo de webhook para receber os avisos, e um passo HTTP com o cabeçalho `Authorization: Bearer slc_...` para perguntar. Se a ferramenta não confere assinatura, trate o endereço dela como senha, e antes de agir leia o horário de novo com a chave.

## 8. Ligar uma IA
Para quem usa Claude, ChatGPT, Cursor ou outro programa que fale MCP. Não precisa programar. A clínica liga o módulo **Ligar uma IA**, e quem cuida das ligações abre **Ligações, Ligar uma IA**.

O endereço é um só: `https://suaclinica.silvea.app/mcp`.

- **Claude:** Configurações, Conectores, Adicionar conector personalizado. Cole o endereço e toque em Conectar.
- **ChatGPT:** Configurações, Apps e conectores, Avançado, modo de desenvolvedor. Crie com o endereço e escolha OAuth.
- **Claude Code:** `claude mcp add --transport http silvea https://suaclinica.silvea.app/mcp`, depois `/mcp` lá dentro.
- **Cursor e outros:** crie a chave na tela e cole o texto pronto que ela dá. Por fora, é `Authorization: Bearer slc_...` no mesmo endereço.

Nos três primeiros, a Silvea abre e mostra quem está pedindo. A gerência marca o que a IA alcança, escolhe como ela age e confirma com o PIN. O programa pode mudar o nome dos botões dele.

**Como ela age.** *Só lê*: responde e não muda nada. *Pede e espera o sim*: o que ela quer mudar aparece em Hoje, no sino e em Recados, Pedidos da IA, com o antes e o depois; alguém aprova, ajusta ou recusa. *Faz sozinha*: marca, confirma, desmarca e corrige cadastro na hora, e tudo se desfaz pelo histórico.

**O que experimentar:** "quem falta confirmar amanhã?", "feche o dia de hoje para mim", "marque a Vera no primeiro horário livre de quinta". Os roteiros prontos aparecem no programa que mostra prompts.

**O que nunca sai:** prontuário, receita, exame, anotação e o texto da opinião. O que sai, com nome e telefone se você deixar, passa pela empresa que faz a IA: confira o contrato dela com a clínica antes de ligar.

Quem programa um cliente encontra o contrato em `API-LIGACOES.md`. `node ferramentas/mcp_prova.mjs` faz o caminho inteiro com o cliente oficial.
