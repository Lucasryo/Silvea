/* Silvea: abre a página de marcar da clínica. Não guarda nada, não conta visita e não chama ninguém de fora. */
(function () {
  var s = document.currentScript;
  if (!s) return;
  var a = document.createElement('a');
  a.href = new URL('/marcar', s.src).href;
  a.target = '_blank';
  a.rel = 'noopener';
  a.textContent = s.getAttribute('data-texto') || 'Marcar consulta';
  a.style.cssText =
    'display:inline-block;padding:13px 20px;border-radius:9px;background:#F9B52B;color:#1D1608;' +
    'font:600 16px/1.2 Inter,system-ui,sans-serif;text-decoration:none';
  s.parentNode.insertBefore(a, s);
})();
