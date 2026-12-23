#!/usr/bin/env bash
# Liga um celular simulado, põe o aplicativo nele e percorre o caminho inteiro contra o servidor de exemplo.
# Uso: .github/celular.sh pasta-das-imagens. O servidor já responde em 8081 e os dois APKs já estão montados.
set -euo pipefail
saida=${1:?diga a pasta das imagens}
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
emulator -avd silvea -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect -camera-back emulated -memory 3072 -cores 3 >"$saida/celular.log" 2>&1 &
celular=$!
fim() {
  local r=$?
  tail -n 20 "$saida/celular.log"
  PRAZO=20
  adb logcat -d >"$saida/registro.log" 2>/dev/null || true
  adb root >/dev/null 2>&1 || true
  adb wait-for-device || true
  adb pull /sdcard/Android/data/app.silvea.teste/files/passos/. "$saida" >/dev/null 2>&1 || true
  adb emu kill >/dev/null 2>&1 || kill "$celular" 2>/dev/null || true
  exit "$r"
}
trap fim EXIT

ligou=
for _ in $(seq 150); do
  kill -0 "$celular" 2>/dev/null || { echo "O celular simulado não ligou."; exit 1; }
  if [ "$(PRAZO=5 adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; then ligou=1; break; fi
  sleep 2
done
[ -n "$ligou" ] || { echo "O celular simulado não terminou de ligar."; exit 1; }
passo prepara
# Logo depois de ligar, a conversa ainda cai uma vez ou outra: tenta de novo.
teima() { for _ in 1 2 3 4 5; do "$@" && return; sleep 4; adb wait-for-device; done; return 1; }
for a in window_animation_scale transition_animation_scale animator_duration_scale; do teima adb shell settings put global $a 0; done
teima adb shell settings put secure show_ime_with_hard_keyboard 1
# O servidor de exemplo da máquina aparece dentro do celular no mesmo endereço.
teima adb reverse tcp:8081 tcp:8081

apks=aplicativo/android/app/build/outputs/apk
passo instala
teima adb install -r -g "$apks/debug/app-debug.apk"
teima adb install -r "$apks/androidTest/debug/app-debug-androidTest.apk"
adb shell dumpsys webviewupdate | grep -i 'current webview' || true

passo percorre
# O `am` sai com zero mesmo quando o teste falha: quem decide é o texto.
PRAZO=600 adb shell am instrument -w app.silvea.teste.test/androidx.test.runner.AndroidJUnitRunner | tee "$saida/resultado.txt"
grep -q '^OK (' "$saida/resultado.txt"
