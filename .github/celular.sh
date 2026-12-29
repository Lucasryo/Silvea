#!/usr/bin/env bash
# Liga um celular simulado, põe o aplicativo nele e percorre o caminho inteiro contra o servidor de exemplo.
# Uso: .github/celular.sh pasta-das-imagens [parte]. O servidor já responde em 8081 e os dois APKs já estão montados.
# Sem parte, é o caminho inteiro. Com parte, é a galeria só de quem ela diz, como `@lumiar` ou `aparelho`.
set -euo pipefail
saida=${1:?diga a pasta das imagens}
parte=${2:-}
imagem="system-images;android-${API:-36};google_apis;x86_64"
sdk=${ANDROID_HOME:?}
export PATH="$sdk/cmdline-tools/latest/bin:$sdk/emulator:$sdk/platform-tools:$PATH"
# Os dois programas do SDK escolhem pastas diferentes quando a máquina define XDG_CONFIG_HOME: aqui é uma só.
export ANDROID_AVD_HOME="${RUNNER_TEMP:-/tmp}/avd"
mkdir -p "$saida" "$ANDROID_AVD_HOME"
passo() { echo "== $(date +%T) $*"; }
# Nada espera para sempre: cada conversa com o celular tem prazo.
adb() { timeout "${PRAZO:-120}" "$sdk/platform-tools/adb" "$@"; }

passo baixa
(yes || true) | sdkmanager --licenses >/dev/null
sdkmanager --install emulator platform-tools "$imagem" >/dev/null
echo no | avdmanager --silent create avd --force -n silvea -k "$imagem" -d pixel_7

passo liga
# Com swiftshader, o emulador 37 cai (falha dele) quando uma tela desenha em 3D.
emulator -avd silvea -no-window -no-audio -no-boot-anim -no-snapshot -gpu "${GPU:-swangle_indirect}" -camera-back emulated -memory 4096 -cores 3 >"$saida/celular.log" 2>&1 &
celular=$!
fim() {
  local r=$?
  # Celular morto e celular ocupado têm causas diferentes: o registro diz qual foi.
  if kill -0 "$celular" 2>/dev/null; then echo "O celular simulado continua de pé."; else echo "O celular simulado caiu."; sudo dmesg 2>/dev/null | tail -n 6 || true; fi
  free -m
  [ -z "${busca:-}" ] || kill "$busca" "$ouve" 2>/dev/null || true
  tail -n 20 "$saida/celular.log"
  PRAZO=20
  adb pull /data/local/tmp/passos/. "$saida" >/dev/null 2>&1 || true
  adb pull /sdcard/Android/data/app.silvea.teste/files/passos/. "$saida" >/dev/null 2>&1 || true
  adb emu kill >/dev/null 2>&1 || kill "$celular" 2>/dev/null || true
  exit "$r"
}
trap fim EXIT

espera_ligar() {
  for _ in $(seq 150); do
    kill -0 "$celular" 2>/dev/null || { echo "O celular simulado não ligou."; exit 1; }
    [ "$(PRAZO=5 adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" != 1 ] || return 0
    sleep 2
  done
  echo "O celular simulado não terminou de ligar."
  exit 1
}
espera_ligar
passo prepara
# Logo depois de ligar, a conversa ainda cai uma vez ou outra: tenta de novo.
teima() { for _ in 1 2 3 4 5; do "$@" && return; sleep 4; adb wait-for-device; done; return 1; }
# Em português e no fuso das clínicas de exemplo. Trocar a língua reinicia o Android: feito aqui, com espera, ele não reinicia no meio do teste.
# O aparelho reinicia a conversa para virar administrador, e às vezes responde antes de virar.
vira_root() { adb root; sleep 3; adb wait-for-device; [ "$(adb shell id -u | tr -d '\r')" = 0 ]; }
# E pode deixar de ser logo depois: cada tentativa confere de novo antes de trocar a língua.
em_portugues() { vira_root && adb shell "setprop persist.sys.locale pt-BR; setprop sys.boot_completed 0; stop; start"; }
teima em_portugues
espera_ligar
sleep 5
teima adb shell settings put global auto_time_zone 0
teima adb shell cmd alarm set-timezone "${FUSO:-America/Sao_Paulo}"
adb shell date
# Parado por padrão. Com ANIMA=1, o celular fica como sai da loja, com tudo em movimento.
for a in window_animation_scale transition_animation_scale animator_duration_scale; do teima adb shell settings put global $a "${ANIMA:-0}"; done
teima adb shell settings put secure show_ime_with_hard_keyboard 1
# O servidor de exemplo da máquina aparece dentro do celular no mesmo endereço.
teima adb reverse tcp:8081 tcp:8081

apks=aplicativo/android/app/build/outputs/apk
passo instala
teima adb install -r "$apks/debug/app-debug.apk"
teima adb install -r "$apks/androidTest/debug/app-debug-androidTest.apk"
adb shell dumpsys webviewupdate | grep -i 'current webview' || true

# As imagens e o registro saem enquanto o caminho anda: se o celular cair, o que já foi visto fica.
teima adb shell 'rm -rf /data/local/tmp/passos; mkdir -p /data/local/tmp/passos'
PRAZO=1500 adb logcat >"$saida/registro.log" 2>/dev/null &
ouve=$!
while sleep 10; do adb pull /data/local/tmp/passos/. "$saida" >/dev/null 2>&1 || true; done &
busca=$!

passo percorre
# O `am` sai com zero mesmo quando o teste falha: quem decide é o texto.
caso=(-e class app.silvea.CaminhoTeste)
[ -z "$parte" ] || caso=(-e class app.silvea.GaleriaTeste -e quem "$parte")
PRAZO=1200 adb shell am instrument -w "${caso[@]}" app.silvea.teste.test/androidx.test.runner.AndroidJUnitRunner | tee "$saida/resultado.txt"
grep -q '^OK (' "$saida/resultado.txt"
