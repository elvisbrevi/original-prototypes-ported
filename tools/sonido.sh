#!/usr/bin/env bash
# Convierte un audio bajado de ElevenLabs (ver games/coleccion/sonido.json) al formato de la
# colección: Ogg Vorbis mono. La música se vuelve un loop sin corte: su último segundo y medio se
# funde con el comienzo (el resultado dura 1,5 s menos).
#
# Uso: tools/sonido.sh musica|efecto|loop <entrada> <salida.ogg>
#   loop: un efecto continuo que ElevenLabs ya generó en loop (un motor): se convierte sin recortar.
set -euo pipefail
tipo="${1:?uso: tools/sonido.sh musica|efecto|loop <entrada> <salida.ogg>}"
entrada="${2:?falta la entrada}"
salida="${3:?falta la salida}"
mkdir -p "$(dirname "$salida")"
case "$tipo" in
musica)
    # Dos lecturas del mismo archivo: con asplit, acrossfade se queda esperando y no sale nada.
    ffmpeg -nostdin -v error -y -i "$entrada" -i "$entrada" -filter_complex \
        "[0]atrim=start=1.5,asetpts=PTS-STARTPTS[cuerpo];[1]atrim=end=1.5,asetpts=PTS-STARTPTS[inicio];[cuerpo][inicio]acrossfade=d=1.5:c1=qsin:c2=qsin" \
        -ac 1 -ar 44100 -c:a libvorbis -q:a 1 "$salida"
    ;;
efecto)
    # Sin el silencio del final, para que los efectos cortos no ocupen de más.
    ffmpeg -nostdin -v error -y -i "$entrada" -af "areverse,silenceremove=start_periods=1:start_threshold=-50dB,areverse" \
        -ac 1 -ar 44100 -c:a libvorbis -q:a 3 "$salida"
    ;;
loop)
    ffmpeg -nostdin -v error -y -i "$entrada" -ac 1 -ar 44100 -c:a libvorbis -q:a 3 "$salida"
    ;;
*) echo "tipo desconocido: $tipo" >&2; exit 2 ;;
esac
echo "  $salida ($(( $(stat -c %s "$salida") / 1024 )) KB)"
