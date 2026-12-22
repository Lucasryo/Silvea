"""A voz do filme, pelo ElevenLabs: python voz.py escreve voz/*.mp3 e o tempo de cada letra em voz/*.json, que som.py usa.
A chave não fica aqui: ou o ambiente põe no pedido, ou vem em XI_API_KEY. Sem argumento refaz tudo (perto de 400 letras); com nomes, só eles."""
import base64
import json
import os
import sys
import urllib.request
from pathlib import Path

NARRA, DOUTORA = "WPgqgCVa3mD38JuyODU6", "Pxxu743NJcLUqO1QxfD6"
# nome: (voz, modelo, pressa, texto)
FALAS = {
    "coisas": (NARRA, "eleven_multilingual_v2", 1.0, "A clínica é a hora. O telefone. A consulta. A campainha. O carimbo. O recibo. O caixa. O café frio."),
    "pressa": (NARRA, "eleven_multilingual_v2", 1.2, "A campainha. O carimbo. O recibo. O caixa."),
    "gota": (NARRA, "eleven_multilingual_v2", 1.0, "Tudo isso cabe numa gota."),
    "dia": (NARRA, "eleven_multilingual_v2", 1.0, "Seu dia, pronto."),
    "ela": (NARRA, "eleven_multilingual_v2", 1.0, "Você fala. A Silvea escreve. Ela sugere. Você decide."),
    "dita": (DOUTORA, "eleven_v4", 1.12, "Dor no ombro direito há três semanas, pior à noite."),
    "corpo": (NARRA, "eleven_multilingual_v2", 1.0, "O corpo mostra onde dói. Dente por dente. Papel pronto. Paciente avisado."),
    "areas": (NARRA, "eleven_multilingual_v2", 1.2, "A agenda. O caixa. O estoque. A direção."),
    "erro": (NARRA, "eleven_multilingual_v2", 1.0, "Errou? Desfaz."),
    "desfaz": (NARRA, "eleven_multilingual_v2", 0.85, "Você errou? Então desfaz. Desfaz."),
    "fim": (NARRA, "eleven_multilingual_v2", 1.0, "Silvea. A clínica inteira, numa gota."),
}
pasta = Path(__file__).with_name("voz")
pasta.mkdir(exist_ok=True)
for nome in sys.argv[1:] or FALAS:
    voz, modelo, pressa, texto = FALAS[nome]
    corpo = {"text": texto, "model_id": modelo, "voice_settings": {"stability": 0.5, "similarity_boost": 0.8, "style": 0.15 if voz == NARRA else 0, "use_speaker_boost": True, "speed": pressa}}
    pedido = urllib.request.Request(f"https://api.elevenlabs.io/v1/text-to-speech/{voz}/with-timestamps?output_format=mp3_44100_128", json.dumps(corpo).encode(), {"content-type": "application/json", "xi-api-key": os.environ.get("XI_API_KEY", "pelo-ambiente")})
    r = json.load(urllib.request.urlopen(pedido, timeout=60))
    (pasta / f"{nome}.mp3").write_bytes(base64.b64decode(r["audio_base64"]))
    (pasta / f"{nome}.json").write_text(json.dumps(r["alignment"]))
    print(nome, r["alignment"]["character_end_times_seconds"][-1])
