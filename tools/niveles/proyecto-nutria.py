"""Extrae Nivel_1 de Proyecto Nutria (games/proyecto-nutria/src/nivel.rs y menu.rs, el port del
C# original) a games/coleccion/niveles/proyecto-nutria.txt, en coordenadas de la colección.

Uso: python3 -I tools/niveles/proyecto-nutria.py

El nivel original mide 2850 x 930 px; en la colección se escala por 0.7 y se sube 140 px, así
el suelo queda en y = 490 de la pantalla de 960 x 540 y la cámara solo se desplaza en x.
Los personajes del original se ubican por la esquina superior izquierda de su cuadro de 70 x 70;
aquí se anotan por el centro de los pies. Las cajas (80 x 80) también, por el centro de abajo.
"""

import os
import re
import struct

RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SRC = os.path.join(RAIZ, "games", "proyecto-nutria", "src")
ASSETS = os.path.join(RAIZ, "games", "proyecto-nutria", "assets", "Graficos")
SALIDA = os.path.join(RAIZ, "games", "coleccion", "niveles", "proyecto-nutria.txt")

E = 0.7
SUBIR = 140.0


def x(v):
    return round(v * E, 1)


def y(v):
    return round(v * E - SUBIR, 1)


def largo(v):
    return round(v * E, 1)


def png(ruta):
    with open(ruta, "rb") as f:
        return struct.unpack(">II", f.read(24)[16:24])


def num(s):
    return float(s.strip())


def main():
    nivel = open(os.path.join(SRC, "nivel.rs"), encoding="utf-8").read()
    menu = open(os.path.join(SRC, "menu.rs"), encoding="utf-8").read()
    cuerpo = nivel[nivel.index("pub fn cargar_nivel_1") :]
    cuerpo = cuerpo[: cuerpo.index("MenuPersonajes::cargar")]
    roca_w, _ = png(os.path.join(ASSETS, "Plataformas", "roca.png"))
    caja_w, caja_h = png(os.path.join(ASSETS, "Items", "caja.png"))
    personaje = 70.0  # Rectangle::new(0, 0, 70, 70) en Personaje::cargar

    lineas = [
        "# Proyecto Nutria, Nivel_1 (2009). Generado por tools/niveles/proyecto-nutria.py desde",
        "# games/proyecto-nutria/src/nivel.rs y menu.rs. Coordenadas de la colección: x * 0.7,",
        "# y * 0.7 - 140. Un objeto por línea:",
        "#   ancho W                    paredes en x = 0 y x = W",
        "#   roca x y w h               roca fija, se pisa desde arriba",
        "#   movil h|v x y w desde hasta  roca que va y vuelve en x (h) o en y (v)",
        "#   rampa x0 y0 x1 y1          subida de 45 grados (piedras en fila)",
        "#   caja x y                   caja con pistola (centro de la base)",
        "#   coipo x y / pollo x y      personajes (centro de los pies)",
    ]
    paredes = [
        (num(a), num(c))
        for a, _, c, _ in re.findall(
            r"fija\(r\((-?\d+), (-?\d+), (\d+), (\d+)\), Colision::Lateral\)", cuerpo
        )
    ]
    ancho = max(a for a, _ in paredes)
    lineas.append(f"ancho {largo(ancho)}")

    patron = re.compile(
        r"fija\(r\((-?\d+), (-?\d+), (\d+), (\d+)\), Colision::Superior\)"
        r"|movediza\(vec2\(([\d.]+), ([\d.]+)\), ([\d.]+), ([\d.]+), Movimiento::(\w+)\)"
        r"|subida\(vec2\(([\d.]+), ([\d.]+)\), (\d+)\)"
    )
    for m in patron.finditer(cuerpo):
        g = m.groups()
        if g[0] is not None:
            rx, ry, rw, rh = map(num, g[0:4])
            # El suelo (y la roca de la derecha) pasan la pared: se recortan al nivel.
            rw = min(rw, ancho - rx)
            if rx < 0:
                rw, rx = rw + rx, 0.0
            lineas.append(f"roca {x(rx)} {y(ry)} {largo(rw)} {largo(rh)}")
        elif g[4] is not None:
            px, py, hasta, desde, mov = num(g[4]), num(g[5]), num(g[6]), num(g[7]), g[8]
            if mov == "Horizontal":
                lineas.append(f"movil h {x(px)} {y(py)} {largo(roca_w)} {x(desde)} {x(hasta)}")
            else:
                lineas.append(f"movil v {x(px)} {y(py)} {largo(roca_w)} {y(desde)} {y(hasta)}")
        else:
            # crearSubida: `n` plataformas de 1x1 hacia arriba a la derecha desde (x, y).
            px, py, n = num(g[9]), num(g[10]), int(g[11])
            lineas.append(f"rampa {x(px)} {y(py)} {x(px + n)} {y(py - n)}")

    cajas = re.search(r"let cajas = \[(.*?)\]", cuerpo, re.S).group(1)
    for cx, cy in re.findall(r"\(([\d.]+), ([\d.]+)\)", cajas):
        lineas.append(f"caja {x(num(cx) + caja_w / 2)} {y(num(cy) + caja_h)}")
    for nombre in ("coipo", "pollo"):
        px, py = re.search(nombre + r"\.posicion = vec2\(([\d.]+), ([\d.]+)\)", menu).groups()
        # El coipo arranca en x = 0, pero los límites del nivel lo dejan en x = 51.
        px = max(num(px), 51.0)
        lineas.append(f"{nombre} {x(px + personaje / 2)} {y(num(py) + personaje)}")

    os.makedirs(os.path.dirname(SALIDA), exist_ok=True)
    with open(SALIDA, "w", encoding="utf-8") as f:
        f.write("\n".join(lineas) + "\n")
    print(f"{SALIDA}: {len(lineas)} líneas")


if __name__ == "__main__":
    main()
