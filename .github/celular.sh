#!/usr/bin/env bash
# Liga um celular simulado, põe o aplicativo nele e percorre o caminho inteiro contra o servidor de exemplo.
# Uso: .github/celular.sh pasta-das-imagens. O servidor já responde em 8081 e os dois APKs já estão montados.
set -euo pipefail
saida=${1:?diga a pasta das imagens}
imagem="system-images;android-${API:-36};google_apis;x86_64"
sdk=${ANDROID_HOME:?}
export PATH="$sdk/cmdline-tools/latest/bin:$sdk/emulator:$sdk/platform-tools:$PATH"
mkdir -p "$saida"

(yes || true) | sdkmanager --licenses >/dev/null
sdkmanager --install emulator platform-tools "$imagem" >/dev/null
echo no | avdmanager --silent create avd --force -n silvea -k "$imagem" -d pixel_7

emulator -avd silvea -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect -camera-back emulated -memory 3072 -cores 3 >"$saida/celular.log" 2>&1 &
celular=$!
fim() {
  local r=$?
  adb logcat -d >"$saida/registro.log" 2>/dev/null || true
  adb pull /sdcard/Android/data/app.silvea.teste/files/passos/. "$saida" >/dev/null 2>&1 || true
  adb emu kill >/dev/null 2>&1 || kill "$celular" 2>/dev/null || true
  exit "$r"
}
trap fim EXIT

timeout 300 adb wait-for-device
timeout 300 bash -c 'until [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d "\r")" = 1 ]; do sleep 2; done'
adb root >/dev/null && adb wait-for-device
for a in window_animation_scale transition_animation_scale animator_duration_scale; do adb shell settings put global $a 0; done
adb shell settings put secure show_ime_with_hard_keyboard 1
# O servidor de exemplo da máquina aparece dentro do celular no mesmo endereço.
adb reverse tcp:8081 tcp:8081

apks=aplicativo/android/app/build/outputs/apk
adb install -r -g "$apks/debug/app-debug.apk"
adb install -r "$apks/androidTest/debug/app-debug-androidTest.apk"
adb shell dumpsys webviewupdate | grep -i 'current webview' || true

# O `am` sai com zero mesmo quando o teste falha: quem decide é o texto.
timeout 600 adb shell am instrument -w app.silvea.teste.test/androidx.test.runner.AndroidJUnitRunner | tee "$saida/resultado.txt"
grep -q '^OK (' "$saida/resultado.txt"
