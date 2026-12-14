"""Niveles originales de IMAN para la colección (games/coleccion/src/juegos/iman.rs).

Uso:
    python3 -I tools/niveles/iman.py

Lee Escenario_01 y Escenario_02 de games/iman/src/escenarios.rs (el port de Iman.Escenarios) y
escribe games/coleccion/niveles/iman.txt, un objeto por línea. El tamaño de las plataformas con
dibujo sale de su textura (games/iman/assets/plataformas/0N.png), como en Plataforma.cargar.
"""
import os
import re
import struct

RAIZ = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
FUENTE = os.path.join(RAIZ, "games", "iman", "src", "escenarios.rs")
SALIDA = os.path.join(RAIZ, "games", "coleccion", "niveles", "iman.txt")

CABECERA = """\
# IMAN: los dos escenarios del original, extraídos de games/iman/src/escenarios.rs por
# tools/niveles/iman.py (no editar a mano). Coordenadas del mundo en píxeles de la pantalla virtual
# de la colección (1 px del original = 1 px), con y hacia abajo.
#   repisa x y ancho alto        se pisa solo desde arriba (en el original la dibujaba el fondo)
#   bloque x y ancho alto        sólido por todos lados
#   viga x y ancho alto          losa que se pisa solo desde arriba
#   caja x y ancho alto          cae, se pisa desde arriba y el imán la arrastra
#   barril x y ancho alto        igual que la caja, pero alto
#   ascensor x y ancho alto recorrido velocidad
#                                baja `recorrido` px desde y y vuelve, a `velocidad` px por paso
#   nino x y                     dónde empieza el niño (esquina de arriba a la izquierda)
#   limites x0 x1                el niño no sale de esas x
#   meta x y                     el nivel se gana con el niño en x >= meta.x e y < meta.y
"""

NUM = r"(-?\d+(?:\.\d+)?)"


def tam_png(n):
    with open(os.path.join(RAIZ, "games", "iman", "assets", "plataformas", f"0{n}.png"), "rb") as f:
        ancho, alto = struct.unpack(">II", f.read(24)[16:24])
    return ancho, alto


def entero(s):
    v = float(s)
    assert v == int(v), s
    return int(v)


def nivel(cuerpo):
    lineas = []
    for m in re.finditer(
        r"crear_plataforma\(\s*assets,\s*Rectangle::new\(" + r",\s*".join([NUM] * 4)
        + r"\),\s*Diseno::(\w+),\s*Colision::(\w+),?\s*\)",
        cuerpo,
    ):
        x, y, w, h = (entero(v) for v in m.group(1, 2, 3, 4))
        diseno, colision = m.group(5, 6)
        if diseno == "Null":
            tipo = {"Superior": "repisa", "Total": "bloque"}[colision]
        else:
            # Plataforma.cargar: con dibujo, el cuerpo es el de la textura.
            assert (diseno, colision) == ("D02", "Superior"), m.group(0)
            tipo, (w, h) = "viga", tam_png(2)
        lineas.append(f"{tipo} {x} {y} {w} {h}")
    for m in re.finditer(
        r"crear_plataforma_iman\(\s*assets,\s*vec2\(" + NUM + r",\s*" + NUM
        + r"\),\s*Diseno::D0(\d),\s*Colision::Superior\s*\)",
        cuerpo,
    ):
        n = int(m.group(3))
        tipo = {1: "caja", 4: "barril"}[n]
        lineas.append(f"{tipo} {entero(m.group(1))} {entero(m.group(2))} {' '.join(map(str, tam_png(n)))}")
    for m in re.finditer(
        r"crear_plataforma_movediza\(\s*assets,\s*vec2\(" + NUM + r",\s*" + NUM
        + r"\),\s*Diseno::D03,\s*Movimiento::Vertical,\s*(\d+),\s*(\d+),?\s*\)",
        cuerpo,
    ):
        w, h = tam_png(3)
        x, y = entero(m.group(1)), entero(m.group(2))
        lineas.append(f"ascensor {x} {y} {w} {h} {m.group(3)} {m.group(4)}")
    m = re.search(r"crear_nino\(assets,\s*vec2\(" + NUM + r",\s*" + NUM + r"\)\)", cuerpo)
    lineas.append(f"nino {entero(m.group(1))} {entero(m.group(2))}")
    m = re.search(r"e\.limites = Rectangle::new\(" + r",\s*".join([NUM] * 4) + r"\)", cuerpo)
    x, w = entero(m.group(1)), entero(m.group(3))
    lineas.append(f"limites {x} {x + w}")
    return lineas


def main():
    fuente = open(FUENTE, encoding="utf-8").read()
    partes = re.split(r"pub fn escenario_0(\d)\(", fuente)
    # Escenario.actualizar: `0 => nino.y < 20.0,` y `_ => nino.y < 150.0 && nino.x > 660.0,`.
    metas = re.search(
        r"0 => nino\.y < " + NUM + r",\s*_ => nino\.y < " + NUM + r" && nino\.x > " + NUM + ",",
        fuente,
    )
    assert metas, "no encontré las metas en Escenario.actualizar"
    meta = {1: (0, entero(metas.group(1))), 2: (entero(metas.group(3)), entero(metas.group(2)))}
    salida = [CABECERA]
    for i in range(1, len(partes), 2):
        n = int(partes[i])
        cuerpo = partes[i + 1].split("\n    }\n", 1)[0]
        salida.append(f"nivel {n}")
        salida += nivel(cuerpo)
        salida.append(f"meta {meta[n][0]} {meta[n][1]}")
        salida.append("")
    os.makedirs(os.path.dirname(SALIDA), exist_ok=True)
    with open(SALIDA, "w", encoding="utf-8") as f:
        f.write("\n".join(salida))
    print(f"{SALIDA}: {len(partes) // 2} niveles")


if __name__ == "__main__":
    main()
