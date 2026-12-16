"""Extrae los 3 niveles originales de One Button Prototype (las escenas de Unity guardadas en
games/one-button-prototype/assets/escena.json) a games/coleccion/niveles/one-button-prototype.txt,
en píxeles de la pantalla de 960x540 de la colección: 30 px por unidad de Unity (la cámara original
mostraba 18 unidades de alto), y hacia abajo y el suelo más bajo de cada nivel en y = 480.

Uso:  python3 -I tools/niveles/one-button-prototype.py
"""

import json
import math
import pathlib

RAIZ = pathlib.Path(__file__).resolve().parents[2]
ORIGEN = RAIZ / "games/one-button-prototype/assets/escena.json"
DESTINO = RAIZ / "games/coleccion/niveles/one-button-prototype.txt"

ESCALA = 30.0
Y_SUELO = 480.0
# Los "Piso" que son tierra maciza hasta el fondo (el resto son plataformas flotantes o paredes).
SUELOS = [{"Piso", "Piso (1)", "Piso (2)"}, {"Piso"}, {"Piso"}]
# Sprites de adorno y la celda del atlas que los representa.
ADORNOS = {"Grass": "hierba", "Flowers": "flor", "foliage": "hojas", "foliage1": "hojas", "lianas": "hojas"}
# PlatformerCharacter2D: el pie del héroe es el fondo de su CircleCollider2D (centro -0.45, radio
# 0.16, escala 1.7715).
PIE_HEROE = (0.45 + 0.16) * 1.771533


def matriz(o):
    x, y = o["posicion"][:2]
    a = 2 * math.atan2(o["rotacion"][2], o["rotacion"][3])
    sx, sy = o["escala"][:2]
    c, s = math.cos(a), math.sin(a)
    return [[c * sx, -s * sy, x], [s * sx, c * sy, y]]


def componer(a, b):
    return [
        [a[0][0] * b[0][0] + a[0][1] * b[1][0], a[0][0] * b[0][1] + a[0][1] * b[1][1],
         a[0][0] * b[0][2] + a[0][1] * b[1][2] + a[0][2]],
        [a[1][0] * b[0][0] + a[1][1] * b[1][0], a[1][0] * b[0][1] + a[1][1] * b[1][1],
         a[1][0] * b[0][2] + a[1][1] * b[1][2] + a[1][2]],
    ]


def aplicar(m, p):
    return (m[0][0] * p[0] + m[0][1] * p[1] + m[0][2], m[1][0] * p[0] + m[1][1] * p[1] + m[1][2])


def nivel(escena, n, sprites):
    por_id = {o["id"]: o for o in escena}

    def mundo(o):
        m = matriz(o)
        giro = 2 * math.degrees(math.atan2(o["rotacion"][2], o["rotacion"][3]))
        while o["padre"] is not None:
            o = por_id[o["padre"]]
            m = componer(matriz(o), m)
            giro += 2 * math.degrees(math.atan2(o["rotacion"][2], o["rotacion"][3]))
        return m, giro % 360

    def caja(m, puntos):
        p = [aplicar(m, q) for q in puntos]
        xs, ys = [q[0] for q in p], [q[1] for q in p]
        return min(xs), min(ys), max(xs), max(ys)

    solidos, pinchos, cosas, adornos, cielo = [], [], [], [], "noche"
    for o in escena:
        if not o["activo"]:
            continue
        m, giro = mundo(o)
        nombre = o["nombre"]
        for c in o["componentes"]:
            t = c["tipo"]
            if t == "SpriteRenderer" and c["activo"]:
                if c["sprite"] == "Back-sun":
                    cielo = "atardecer"
                if c["sprite"] in ADORNOS:
                    tam = sprites[c["sprite"]]["tamano"]
                    cx, cy = aplicar(m, (0, 0))
                    lado = max(abs(tam[0] * m[0][0]) + abs(tam[1] * m[0][1]),
                               abs(tam[0] * m[1][0]) + abs(tam[1] * m[1][1]))
                    adornos.append((ADORNOS[c["sprite"]], cx, cy, lado))
            if t == "BoxCollider2D" and c["activo"] and not c["trigger"]:
                (cx, cy), (w, h) = c["centro"], c["tamano"]
                b = caja(m, [(cx + dx * w / 2, cy + dy * h / 2) for dx in (-1, 1) for dy in (-1, 1)])
                if "Dragon" in nombre:
                    vel = next(k["campos"]["m_MaxSpeed"] for k in o["componentes"]
                               if k.get("script") == "PlatformerDragon2D")
                    cosas.append(("dragon", (b[0] + b[2]) / 2, b[1], vel * ESCALA))
                elif "ParedRight" in nombre:
                    solidos.append(("pared_der", b))
                elif "ParedLeft" in nombre:
                    solidos.append(("pared_izq", b))
                elif "Piso" in nombre:
                    kind = "suelo" if nombre in SUELOS[n] else "piso"
                    if kind == "piso" and b[3] - b[1] > b[2] - b[0]:
                        kind = "bloque"
                    solidos.append((kind, b))
            if t == "PolygonCollider2D" and c["trigger"]:
                b = caja(m, [(x + c["centro"][0], y + c["centro"][1]) for cam in c["caminos"] for x, y in cam])
                if "Spike" in nombre:
                    # El sprite de pinchos apunta hacia arriba; girado 90° apunta a la izquierda.
                    pinchos.append((b, {0: "arriba", 90: "izquierda", 180: "abajo", 270: "derecha"}[round(giro / 90) % 4 * 90]))
                elif "Final" in nombre:
                    cosas.append(("estrella", (b[0] + b[2]) / 2, (b[1] + b[3]) / 2))
            if t == "MonoBehaviour" and c.get("script") == "PlatformerCharacter2D":
                x, y = aplicar(m, (0, 0))
                cosas.append(("heroe", x, y - PIE_HEROE))

    # Unity used tiny wall colliders embedded in the ends of floating decks.
    # Keep posts and freestanding walls, including those touching a deck.
    decks = [b for k, b in solidos if k == "piso"]

    def end_cap(k, b):
        if k not in ("pared_der", "pared_izq"):
            return False
        cx, cy = (b[0] + b[2]) / 2, (b[1] + b[3]) / 2
        return any(x0 <= cx <= x1 and y0 <= cy <= y1 and b[3] - b[1] <= y1 - y0 + 0.1 / ESCALA
                   for x0, y0, x1, y1 in decks)

    solidos = [(k, b) for k, b in solidos if not end_cap(k, b)]
    x0 = min(min(b[0] for _, b in solidos), min(b[0] for b, _ in pinchos))
    y_ref = min(b[3] for k, b in solidos if k == "suelo")
    px = lambda x: round((x - x0) * ESCALA, 1)  # noqa: E731
    py = lambda y: round(Y_SUELO - (y - y_ref) * ESCALA, 1)  # noqa: E731
    rect = lambda b: f"{px(b[0])} {py(b[3])} {round((b[2] - b[0]) * ESCALA, 1)} {round((b[3] - b[1]) * ESCALA, 1)}"  # noqa: E731

    lineas = [f"nivel {n + 1} {cielo}"]
    orden = {"suelo": 0, "piso": 1, "bloque": 1, "pared_der": 2, "pared_izq": 3}
    for k, b in sorted(solidos, key=lambda s: (orden[s[0]], s[1][0])):
        lineas.append(f"{k} {rect(b)}")
    for b, d in sorted(pinchos, key=lambda p: p[0][0]):
        lineas.append(f"pinchos {rect(b)} {d}")
    for c in sorted(cosas):
        if c[0] == "dragon":
            lineas.append(f"dragon {px(c[1])} {py(c[2])} {round(c[3], 1)}")
        else:
            lineas.append(f"{c[0]} {px(c[1])} {py(c[2])}")
    for k, x, y, lado in sorted(adornos):
        lineas.append(f"{k} {px(x)} {py(y)} {round(min(lado * ESCALA, 140), 1)}")
    return lineas


def main():
    datos = json.loads(ORIGEN.read_text(encoding="utf-8"))
    assert len(datos["escenas"]) == len(datos["niveles"]) == 3
    salida = [
        "# One Button Prototype: los 3 niveles originales (Assets/_Niveles/1..3.unity), en píxeles de",
        "# la pantalla de 960x540 (30 px por unidad, y hacia abajo). Generado por",
        "# tools/niveles/one-button-prototype.py; no editar a mano.",
        "# piso is a one-way platform. bloque is a solid vertical block.",
        "# suelo/piso/bloque/pared_der/pared_izq x y ancho alto  (suelo: tierra hasta el fondo; pared_der",
        "#   da vuelta al robot hacia la izquierda y pared_izq hacia la derecha)",
        "# pinchos x y ancho alto dirección · heroe x pies · dragon x pies velocidad · estrella x y",
        "# hierba/flor/hojas x y lado (adornos)",
    ]
    for n, escena in enumerate(datos["escenas"]):
        salida.append("")
        salida += nivel(escena, n, datos["sprites"])
    DESTINO.parent.mkdir(parents=True, exist_ok=True)
    DESTINO.write_text("\n".join(salida) + "\n", encoding="utf-8")
    print(f"escrito {DESTINO.relative_to(RAIZ)}")


if __name__ == "__main__":
    main()
