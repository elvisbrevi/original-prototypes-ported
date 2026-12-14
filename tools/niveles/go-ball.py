"""Los cinco niveles originales de Go Ball (2011) para la colección (games/coleccion).

Uso:
    python3 -I tools/niveles/go-ball.py

Lee las escenas nivel1..nivel5 de games/go-ball/assets/escena.json (las extrajo
games/go-ball/tools/extraer.py) y escribe games/coleccion/niveles/go-ball.txt: una línea por objeto,
en píxeles de la pantalla virtual de 960x540, que el juego embebe con include_str!.

El original es 3D visto de frente: cada caja es un cubo de 2 x 2,5 unidades cuya cara delantera
(un Plane con MeshCollider llamado Front*) da su rectángulo; MoverObjeto la deja arrastrar
(Vertical/Horizontal sin Auto) o la mueve sola (Auto); las sierras (Sierra, malla Circle) cuelgan
de una caja; el fuego son partículas (OuterCore) que matan al tocar la pelota.
"""
import json
import os

RAIZ = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
ESCENA = os.path.join(RAIZ, "games", "go-ball", "assets", "escena.json")
SALIDA = os.path.join(RAIZ, "games", "coleccion", "niveles", "go-ball.txt")

# Una unidad de Unity son 80 px; y = 0 queda a 370 px de arriba (la y de la pantalla crece hacia
# abajo). Así cada nivel cabe de alto en 540 px: del diamante del nivel 3 (y 4,4) al límite de
# caída (y -2).
ESCALA = 80.0
Y0 = 370.0
# El fuego quema donde nacen y suben sus partículas: el elipsoide del emisor (0,2 x 0,8 de semiejes),
# desde la caja en la que arde hasta media unidad sobre el elipsoide (nacen subiendo a 1 unidad/s,
# con una fuerza de 1 y una amortiguación de 0,1 por segundo, y viven de 1 a 2 s). De ancho, 0,2
# más por lado: las llamas miden 1,2 y la colección las dibuja enteras.
FUEGO_MARGEN_X = 0.2
FUEGO_SUBIDA = 0.5


def px(x):
    return round(x * ESCALA)


def py(y):
    return round(Y0 - y * ESCALA)


def rotar(q, v):
    x, y, z, w = q
    vx, vy, vz = v
    tx, ty, tz = 2 * (y * vz - z * vy), 2 * (z * vx - x * vz), 2 * (x * vy - y * vx)
    return (vx + w * tx + (y * tz - z * ty), vy + w * ty + (z * tx - x * tz), vz + w * tz + (x * ty - y * tx))


def matriz_local(o):
    p, q, s = o["posicion"], o["rotacion"], o["escala"]
    ejes = [rotar(q, (s[0], 0, 0)), rotar(q, (0, s[1], 0)), rotar(q, (0, 0, s[2]))]
    return [[ejes[0][i], ejes[1][i], ejes[2][i], p[i]] for i in range(3)] + [[0, 0, 0, 1]]


def por(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]


def aplicar(m, v):
    return tuple(m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2] + m[i][3] for i in range(3))


class Escena:
    def __init__(self, escena, mallas):
        self.objs = {o["id"]: o for o in escena["objetos"]}
        self.orden = escena["objetos"]
        self.mallas = mallas

    def matriz(self, o):
        m = matriz_local(o)
        return m if o["padre"] is None else por(self.matriz(self.objs[o["padre"]]), m)

    def centro(self, o):
        return aplicar(self.matriz(o), (0, 0, 0))

    def caja(self, o):
        """El rectángulo (x0, y0, x1, y1) en unidades que ocupa la malla de `o` vista de frente."""
        malla = comp(o, "MeshFilter")["malla"]
        c, e = self.mallas[malla]["centro"], self.mallas[malla]["extension"]
        m = self.matriz(o)
        pts = [aplicar(m, (c[0] + a * e[0], c[1] + b * e[1], c[2] + g * e[2]))
               for a in (-1, 1) for b in (-1, 1) for g in (-1, 1)]
        return (min(p[0] for p in pts), min(p[1] for p in pts),
                max(p[0] for p in pts), max(p[1] for p in pts))

    def ancestros(self, o):
        while o["padre"] is not None:
            o = self.objs[o["padre"]]
            yield o


def comp(o, tipo, script=None):
    for c in o["componentes"]:
        if c["tipo"] == tipo and (script is None or c.get("script") == script):
            return c
    return None


def material(o):
    r = comp(o, "MeshRenderer")
    return r["materiales"][0] if r and r["materiales"] else ""


def es_caja(o):
    return o["nombre"].startswith("Front") and comp(o, "MeshCollider") and \
        comp(o, "MeshFilter") and comp(o, "MeshFilter")["malla"] == "Plane"


def tipo_caja(mat):
    if mat.startswith("lado"):
        return "pasto"
    if mat.startswith("piedra"):
        return "piedra"
    return "madera"


def nivel(n, e):
    lineas = [f"nivel {n}"]
    jugador = next(o for o in e.orden if comp(o, "MonoBehaviour", "Bola"))
    x, y, _ = e.centro(jugador)
    lineas.append(f"pelota {px(x)} {py(y)}")
    objetivo = next(o for o in e.orden if comp(o, "MonoBehaviour", "Objetivo"))
    x, y, _ = e.centro(objetivo)
    lineas.append(f"diamante {px(x)} {py(y)}")
    lineas.append(f"limite {py(comp(jugador, 'MonoBehaviour', 'Bola')['campos']['limiteMin'])}")

    cajas = [o for o in e.orden if es_caja(o)]
    # De izquierda a derecha, para leer el archivo como se juega.
    cajas.sort(key=lambda o: e.caja(o)[0])
    rects = []
    for o in cajas:
        x0, y0, x1, y1 = e.caja(o)
        rects.append((x0, y0, x1, y1))
        linea = f"caja {tipo_caja(material(o))} {px(x0)} {py(y1)} {px(x1) - px(x0)} {py(y0) - py(y1)}"
        mov = comp(o, "MonoBehaviour", "MoverObjeto")
        if mov:
            f = mov["campos"]
            cy = o["posicion"][1]
            cx = o["posicion"][0]
            # Los límites son de la posición (el centro); el original no deja salir del rango, pero
            # una caja que empieza fuera de él (nivel 1) sí puede volver: el rango la incluye.
            if f["Vertical"]:
                lo, hi = min(f["MinVertical"], cy), max(f["MaxVertical"], cy)
                arriba = lambda c: py(y1 + c - cy)
                if f["Auto"]:
                    linea += f" vaiven-v {arriba(hi)} {arriba(lo)} {round(f['VelocidadVertical'] * ESCALA)} {int(bool(f.get('idaVertical')))}"
                else:
                    linea += f" arrastre-v {arriba(hi)} {arriba(lo)}"
            elif f["Horizontal"]:
                lo, hi = min(f["MinHorizontal"], cx), max(f["MaxHorizontal"], cx)
                izq = lambda c: px(x0 + c - cx)
                if f["Auto"]:
                    linea += f" vaiven-h {izq(lo)} {izq(hi)} {round(f['VelocidadHorizontal'] * ESCALA)} {int(bool(f.get('idaHorizontal')))}"
                else:
                    linea += f" arrastre-h {izq(lo)} {izq(hi)}"
        lineas.append(linea)

    for o in e.orden:
        if o["nombre"] == "Sierra" and comp(o, "MeshCollider"):
            x0, y0, x1, y1 = e.caja(o)
            x, y, _ = e.centro(o)
            linea = f"sierra {px(x)} {py(y)} {round((x1 - x0) / 2 * ESCALA)}"
            padre = next((a for a in e.ancestros(o) if a in cajas), None)
            if padre is not None:
                linea += f" {cajas.index(padre)}"
            lineas.append(linea)

    for o in e.orden:
        if comp(o, "WorldParticleCollider") and comp(o, "EllipsoidParticleEmitter"):
            x, y, _ = e.centro(o)
            el = comp(o, "EllipsoidParticleEmitter")["elipsoide"]
            medio = el[0] + FUEGO_MARGEN_X
            # Arde sobre la caja que tiene debajo (o desde el pie del elipsoide si no hay ninguna).
            pie = max((r[3] for r in rects if r[0] <= x <= r[2] and r[3] <= y + el[1]), default=y - el[1])
            arriba = y + el[1] + FUEGO_SUBIDA
            lineas.append(f"fuego {px(x - medio)} {py(arriba)} {px(x + medio) - px(x - medio)} {py(pie) - py(arriba)}")

    for tipo, grupo in adornos(e):
        cs = [e.caja(r) for r in grupo]
        x0, y0 = min(c[0] for c in cs), min(c[1] for c in cs)
        x1, y1 = max(c[2] for c in cs), max(c[3] for c in cs)
        cx = (x0 + x1) / 2
        # La caja cuyo borde de arriba atraviesa (las rocas están medio hundidas): ahí apoya y con
        # ella se mueve si se arrastra.
        base = next((i for i, r in enumerate(rects) if r[0] <= cx <= r[2] and y0 - 0.05 <= r[3] <= y1), None)
        pie = rects[base][3] if base is not None else y0
        linea = f"adorno {tipo} {px(cx)} {py(pie)} {round(max(x1 - x0, y1 - pie) * ESCALA)}"
        lineas.append(linea + (f" {base}" if base is not None else ""))
    return lineas


def hijos(e, o):
    for h in o["hijos"]:
        h = e.objs[h]
        yield h
        yield from hijos(e, h)


def visible(o):
    return comp(o, "MeshRenderer") and comp(o, "MeshFilter")


def adornos(e):
    """Lo que solo se ve, como (tipo, mallas): rocas, plantas y árboles (un grupo por objeto de
    primer nivel o colgado de una caja) y cada caja de madera sin colisión por separado."""
    for o in e.orden:
        if es_caja(o) or comp(o, "MeshCollider") or comp(o, "MonoBehaviour") or o["nombre"] == "Nube":
            continue
        if visible(o) and material(o).lower().startswith("caja"):
            yield "caja", [o]
            continue
        padre = e.objs[o["padre"]] if o["padre"] is not None else None
        if padre is not None and not es_caja(padre):
            continue
        grupo = [r for r in [o] + list(hijos(e, o))
                 if visible(r) and not material(r).lower().startswith("caja")]
        if not grupo:
            continue
        m = material(grupo[0]).lower()
        yield ("roca" if "piedra" in m else "arbol" if "bark" in m else "planta"), grupo


def main():
    with open(ESCENA, encoding="utf-8") as f:
        datos = json.load(f)
    escenas = {s["nombre"]: s for s in datos["escenas"]}
    lineas = [
        "# Go Ball (2011): los cinco niveles originales, de games/go-ball/assets/escena.json.",
        "# Lo escribe tools/niveles/go-ball.py (no editar a mano). Píxeles de la pantalla virtual:",
        f"# x = {ESCALA:g} * x de Unity, y = {Y0:g} - {ESCALA:g} * y de Unity (crece hacia abajo).",
        "#   nivel N",
        "#   pelota X Y                    centro de la pelota al empezar",
        "#   diamante X Y                  centro del diamante: tocarlo pasa de nivel",
        "#   limite Y                      la pelota que cae más abajo se pierde",
        "#   caja TIPO X Y ANCHO ALTO [MOV]  TIPO: pasto | piedra | madera; X Y: esquina de arriba a la izquierda",
        "#     arrastre-v YMIN YMAX        el jugador la arrastra en vertical (rango de su borde de arriba)",
        "#     arrastre-h XMIN XMAX        el jugador la arrastra en horizontal (rango de su borde izquierdo)",
        "#     vaiven-v YMIN YMAX VEL SUBE va y viene sola a VEL px/s; SUBE: 1 si empieza subiendo",
        "#     vaiven-h XMIN XMAX VEL DER  va y viene sola; DER: 1 si empieza hacia la derecha",
        "#   sierra X Y RADIO [CAJA]       gira siempre; CAJA: índice (desde 0, en este nivel) de la caja de la que cuelga",
        "#   fuego X Y ANCHO ALTO          el rectángulo que quema",
        "#   adorno TIPO X Y TAM [CAJA]    roca | planta | arbol | caja; X Y: el pie, TAM: el lado; CAJA: en la que apoya",
    ]
    for n in range(1, 6):
        lineas.append("")
        lineas += nivel(n, Escena(escenas[f"nivel{n}"], datos["mallas"]))
    os.makedirs(os.path.dirname(SALIDA), exist_ok=True)
    with open(SALIDA, "w", encoding="utf-8") as f:
        f.write("\n".join(lineas) + "\n")
    print(f"{SALIDA}: {len(lineas)} líneas")


if __name__ == "__main__":
    main()
