#!/usr/bin/env bash
# Instala programa do Ubuntu sem esperar o espelho dele, que às vezes anda a 150 kB/s e segura a máquina por minutos.
# Na primeira vez roda o comando e deixa os pacotes na pasta, que o GitHub guarda. Nas outras, instala dela, sem rede.
# Se o guardado não servir mais, roda o comando de sempre.
# Uso: pacotes.sh <pasta> <comando que instala com apt-get>
set -euo pipefail
pasta=${1:?diga a pasta}
shift
baixados=/var/cache/apt/archives

if compgen -G "$pasta/*.deb" >/dev/null; then
  # Um pacote às vezes pede a versão nova do outro, e os dois vêm na mesma leva: ele espera o par em vez de recusar.
  if sudo DEBIAN_FRONTEND=noninteractive dpkg --auto-deconfigure -i "$pasta"/*.deb >/dev/null; then
    echo "Instalou $(ls "$pasta" | wc -l) pacotes guardados."
    exit 0
  fi
  echo "::notice::Os pacotes guardados não serviram. Baixando de novo."
  # Endireita o que tiver ficado pela metade antes de seguir.
  sudo apt-get update -q
  sudo apt-get install -yqf
  "$@"
  exit 0
fi

echo 'APT::Keep-Downloaded-Packages "true";' | sudo tee /etc/apt/apt.conf.d/99-guarda >/dev/null
sudo rm -f "$baixados"/*.deb
"$@"
mkdir -p "$pasta"
# Quando a máquina já vem com tudo, não há o que guardar.
find "$baixados" -maxdepth 1 -name '*.deb' -exec cp -t "$pasta" {} +
echo "Guardou $(ls "$pasta" | wc -l) pacotes para a próxima."
