// O vigia do aplicativo instalado. Faz uma coisa só: quando a página não chega, mostra que a internet caiu, em vez do
// erro do navegador. Não guarda nada no aparelho, de propósito: computador de recepção é de todo mundo, e o que passa
// por aqui é dado de saúde. A página vai escrita neste arquivo, então mudou o texto, o aparelho já troca sozinho.
const PAGINA = `<!doctype html><html lang="pt-BR"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="theme-color" content="#FFFFFF"><title>Sem internet</title><style>
*{box-sizing:border-box}body{display:grid;place-items:center;min-height:100vh;min-height:100dvh;margin:0;padding:24px;background:#fff;color:#17181A;font:15px/1.5 Inter,system-ui,-apple-system,'Segoe UI',sans-serif}
main{max-width:360px;text-align:center}svg{width:56px;height:56px;animation:cai 2.4s cubic-bezier(.22,1,.36,1) infinite alternate}h1{margin:20px 0 6px;font-size:21px;font-weight:600;letter-spacing:-.022em;line-height:1.25}p{margin:0;color:#54565A}
button{min-height:44px;margin-top:22px;padding:0 20px;border:0;border-radius:9px;background:#F9B52B;color:#1D1608;font:inherit;font-weight:600;cursor:pointer}button:focus-visible{outline:2px solid #17181A;outline-offset:2px}
@keyframes cai{from{transform:translateY(-6px)}to{transform:translateY(6px)}}@media(prefers-reduced-motion:reduce){svg{animation:none}}
</style></head><body><main><svg viewBox="3 6.4 40 40" aria-hidden="true"><g transform="rotate(42 24 26)"><path fill="#F9B52B" d="M24 2C24 2 41 17.5 41 29.5A17 17 0 0 1 7 29.5C7 17.5 24 2 24 2Z"/><path d="M24 0C24 11 14.5 14 16 22.5S31 29 31.5 37C31.8 41.5 28 45 25 48" fill="none" stroke="#fff" stroke-width="4.4"/></g></svg>
<h1>Sem conexão com a Silvea</h1><p role="status">Confira a internet deste aparelho. Quando ela voltar, a tela abre sozinha onde você estava.</p><button autofocus>Tentar agora</button></main><script>
var volta=function(){location.reload()};document.querySelector('button').onclick=volta;addEventListener('online',volta);
setInterval(function(){if(!document.hidden)fetch('/saude',{cache:'no-store'}).then(function(r){if(r.ok)volta()},function(){})},4000);
</script></body></html>`;

const caiu = () =>
  new Response(PAGINA, {
    status: 503,
    headers: {
      'content-type': 'text/html; charset=utf-8',
      'cache-control': 'no-store',
      'content-security-policy': "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
    },
  });

self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (e) => e.waitUntil(self.clients.claim()));
self.addEventListener('fetch', (e) => {
  // Só a abertura de página. Peça, foto, papel e tudo da API seguem direto, sem passar por aqui.
  if (e.request.mode !== 'navigate' || e.request.method !== 'GET') return;
  e.respondWith(
    // 502 e 504 são da porta de https quando o servidor está trocando de versão: para a pessoa, dá no mesmo.
    fetch(e.request).then((r) => (r.status === 502 || r.status === 504 ? caiu() : r), caiu),
  );
});
