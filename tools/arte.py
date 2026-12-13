"""Arte de la colección (games/coleccion): un atlas de 4x4 sprites por juego, remasterizado con la
API de imágenes de OpenAI a partir de los sprites originales.

Uso:
    python3 -I tools/arte.py local [slug ...]    # atlas provisional con los sprites originales
    python3 -I tools/arte.py generar [slug ...]  # una imagen de OpenAI por juego (OPENAI_API_KEY)
    python3 -I tools/arte.py generar --otra-vez slug   # vuelve a pagar por ese juego

Cada juego describe sus celdas en games/coleccion/arte/<slug>.json:
    {"titulo": "...", "tema": "...", "paleta": "...", "celdas": [{"ref": "games/x/assets/a.png",
     "recorte": [x, y, w, h], "es": "the hero running, side view facing right"}, ...]}
La celda i del atlas es la entrada i de "celdas" (máximo 16); "ref" y "recorte" son opcionales.

Para gastar lo mínimo: una sola llamada por juego (images/edits con la hoja de referencia de
1024x1024 como imagen de entrada: el modelo redibuja cada celda en su sitio), calidad baja de
gpt-image-2.6-flare por defecto (~US$0,03 por juego), y la respuesta cruda se guarda en target/arte/ia/<slug>.png para no volver
a pagarla (recortar otra vez el atlas no llama a la API). El atlas final son 4x4 celdas de 128 px
en PNG de paleta: games/coleccion/assets/<slug>.png.
"""
import base64
import json
import os
import sys
import urllib.error
import urllib.request
import uuid

from PIL import Image

RAIZ = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
ARTE = os.path.join(RAIZ, "games", "coleccion", "arte")
ATLAS = os.path.join(RAIZ, "games", "coleccion", "assets")
CACHE = os.path.join(RAIZ, "target", "arte")
LADO, REJILLA, CELDA = 1024, 4, 128  # hoja de referencia, celdas por lado, celda del atlas
PASO = LADO // REJILLA
MODELO = os.environ.get("ARTE_MODELO", "gpt-image-2.6-flare")
CALIDAD = os.environ.get("ARTE_CALIDAD", "low")

ESTILO = (
    "Remaster of a 2D video game sprite sheet. The input image is a 4x4 grid of 256-pixel cells "
    "with the ORIGINAL sprites of the game '{titulo}'. Redraw every cell, in the SAME grid "
    "position, as a minimalist flat vector game sprite: clean geometric shapes, bold readable "
    "silhouette, at most 4 flat colors per sprite plus a thin dark outline, no gradients, no "
    "texture, no text, no drop shadow. Keep the identity of each original sprite (pose, colors, "
    "proportions) but simplified. Each object centered in its own cell, filling about 80% of it "
    "and never touching the neighbouring cells. Fully transparent background, nothing drawn "
    "outside the objects. Theme: {tema}. Palette: {paleta}. Cells, row by row from the top left:\n"
)


def juegos(pedidos):
    todos = sorted(f[:-5] for f in os.listdir(ARTE) if f.endswith(".json"))
    malos = set(pedidos) - set(todos)
    if malos:
        sys.exit(f"sin arte/<slug>.json: {', '.join(sorted(malos))}")
    return pedidos or todos


def leer(slug):
    with open(os.path.join(ARTE, f"{slug}.json"), encoding="utf-8") as f:
        spec = json.load(f)
    if not 0 < len(spec["celdas"]) <= REJILLA * REJILLA:
        sys.exit(f"{slug}: hacen falta de 1 a {REJILLA * REJILLA} celdas")
    return spec


def referencia(slug, spec):
    """La hoja de 1024x1024 con cada sprite original escalado al 80% de su celda."""
    hoja = Image.new("RGBA", (LADO, LADO), (0, 0, 0, 0))
    for i, celda in enumerate(spec["celdas"]):
        if "ref" not in celda:
            continue
        im = Image.open(os.path.join(RAIZ, celda["ref"])).convert("RGBA")
        if "recorte" in celda:
            x, y, w, h = celda["recorte"]
            im = im.crop((x, y, x + w, y + h))
        im = ajustar(im, int(PASO * 0.8))
        x0, y0 = (i % REJILLA) * PASO, (i // REJILLA) * PASO
        hoja.alpha_composite(im, (x0 + (PASO - im.width) // 2, y0 + (PASO - im.height) // 2))
    os.makedirs(os.path.join(CACHE, "ref"), exist_ok=True)
    hoja.save(os.path.join(CACHE, "ref", f"{slug}.png"))
    return hoja


def ajustar(im, lado):
    """Escala sin deformar para que el lado mayor mida `lado`."""
    escala = lado / max(im.size)
    return im.resize((max(1, round(im.width * escala)), max(1, round(im.height * escala))), Image.LANCZOS)


def atlas(slug, hoja, celdas):
    """Recorta la hoja de 4x4 en celdas de 128 px, cada sprite ajustado a su caja visible."""
    salida = Image.new("RGBA", (CELDA * REJILLA, CELDA * REJILLA), (0, 0, 0, 0))
    hoja = hoja.convert("RGBA").resize((LADO, LADO), Image.LANCZOS)
    for i in range(celdas):
        x0, y0 = (i % REJILLA) * PASO, (i // REJILLA) * PASO
        im = hoja.crop((x0, y0, x0 + PASO, y0 + PASO))
        # Restos casi transparentes del modelo o de los vecinos no cuentan para la caja.
        caja = im.getchannel("A").point(lambda a: 255 if a > 24 else 0).getbbox()
        if not caja:
            print(f"  aviso: {slug} celda {i} vacía")
            continue
        im = ajustar(im.crop(caja), CELDA - 4)
        x, y = (i % REJILLA) * CELDA, (i // REJILLA) * CELDA
        salida.alpha_composite(im, (x + (CELDA - im.width) // 2, y + (CELDA - im.height) // 2))
    os.makedirs(ATLAS, exist_ok=True)
    ruta = os.path.join(ATLAS, f"{slug}.png")
    salida.quantize(64, method=Image.Quantize.FASTOCTREE).save(ruta, optimize=True)
    print(f"  {os.path.relpath(ruta, RAIZ)} ({os.path.getsize(ruta) // 1024} KB)")


def pedir_imagen(slug, spec, hoja):
    clave = os.environ.get("OPENAI_API_KEY")
    if not clave:
        sys.exit("falta OPENAI_API_KEY")
    titulo = spec.get("titulo", slug)
    prompt = ESTILO.format(titulo=titulo, tema=spec["tema"], paleta=spec["paleta"])
    prompt += "\n".join(f"{i + 1}. {c['es']}" for i, c in enumerate(spec["celdas"]))
    prompt += f"\nCells {len(spec['celdas']) + 1} to 16 stay empty." if len(spec["celdas"]) < 16 else ""
    ruta_ref = os.path.join(CACHE, "ref", f"{slug}.png")
    campos = {"model": MODELO, "prompt": prompt, "size": f"{LADO}x{LADO}", "quality": CALIDAD,
              "background": "transparent", "output_format": "png", "n": "1"}
    with open(ruta_ref, "rb") as f:
        cuerpo, tipo = multipart(campos, ("image[]", f"{slug}.png", f.read()))
    peticion = urllib.request.Request("https://api.openai.com/v1/images/edits", data=cuerpo, headers={
        "Authorization": f"Bearer {clave}", "Content-Type": tipo})
    try:
        with urllib.request.urlopen(peticion, timeout=300) as r:
            respuesta = json.load(r)
    except urllib.error.HTTPError as e:
        sys.exit(f"{slug}: OpenAI respondió {e.code}: {e.read().decode(errors='replace')[:500]}")
    uso = respuesta.get("usage", {})
    print(f"  {MODELO}/{CALIDAD}: {uso.get('input_tokens', '?')} tokens de entrada, "
          f"{uso.get('output_tokens', '?')} de salida")
    return base64.b64decode(respuesta["data"][0]["b64_json"])


def multipart(campos, archivo):
    limite = uuid.uuid4().hex
    partes = [f'--{limite}\r\nContent-Disposition: form-data; name="{k}"\r\n\r\n{v}\r\n'.encode()
              for k, v in campos.items()]
    nombre, archivo_nombre, datos = archivo
    partes.append(f'--{limite}\r\nContent-Disposition: form-data; name="{nombre}"; '
                  f'filename="{archivo_nombre}"\r\nContent-Type: image/png\r\n\r\n'.encode() + datos + b"\r\n")
    partes.append(f"--{limite}--\r\n".encode())
    return b"".join(partes), f"multipart/form-data; boundary={limite}"


def main():
    if len(sys.argv) < 2 or sys.argv[1] not in ("local", "generar"):
        sys.exit(__doc__)
    otra_vez = "--otra-vez" in sys.argv
    for slug in juegos([a for a in sys.argv[2:] if a != "--otra-vez"]):
        print(slug)
        spec = leer(slug)
        hoja = referencia(slug, spec)
        if sys.argv[1] == "generar":
            crudo = os.path.join(CACHE, "ia", f"{slug}.png")
            if otra_vez or not os.path.exists(crudo):
                datos = pedir_imagen(slug, spec, hoja)
                os.makedirs(os.path.dirname(crudo), exist_ok=True)
                with open(crudo, "wb") as f:
                    f.write(datos)
            else:
                print(f"  ya generada: {os.path.relpath(crudo, RAIZ)} (--otra-vez para pagarla de nuevo)")
            hoja = Image.open(crudo)
        atlas(slug, hoja, len(spec["celdas"]))


if __name__ == "__main__":
    main()
