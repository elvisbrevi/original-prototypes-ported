#!/usr/bin/env python3
# Extrae los cuatro niveles de The Electric Eel Attack (los mapas XML del editor del motor, en
# games/the-electric-eel-attack/assets/Mapas) a games/coleccion/niveles/the-electric-eel-attack.txt,
# que la colección embebe con include_str!. Escribe un objeto por línea; las reglas que en el
# original estaban en el código (src/niveles.rs: cámara, portales del nivel 2, anguilas que
# reaparecen, plataformas electrificadas, el cañón) van en REGLAS. Al final van las piezas con
# las que el juego arma los niveles generados.
#
# Uso: python3 -I tools/niveles/the-electric-eel-attack.py

import pathlib
import xml.etree.ElementTree as ET

RAIZ = pathlib.Path(__file__).resolve().parents[2]
MAPAS = RAIZ / "games/the-electric-eel-attack/assets/Mapas"
SALIDA = RAIZ / "games/coleccion/niveles/the-electric-eel-attack.txt"

CHOQUE = {"Superior": "S", "Lateral": "L", "Total": "T", "Inferior": "I"}

# Por nivel: tema, desplazamiento vertical (el suelo del nivel 1 está en 582; se sube 2 px para que
# todos los suelos queden en 580), cámara (Nivel.moverCamara) y reglas del código.
REGLAS = {
    1: {"tema": "campo", "dy": -2, "camara": (0, 0, 1020, 600)},
    2: {
        "tema": "cueva",
        "dy": 0,
        # moverCamara(0,-100 .. 0,600): en X la cámara queda fija en 0.
        "camara": (0, -100, 640, 600),
        # Nivel2.actualizar: salir por un costado lleva a otro piso.
        "portales": [
            (640, 120, 9999, 9999, 20, 20),
            (-9999, 120, 0, 9999, 600, 20),
            (-9999, -9999, 0, 120, 600, 160),
            (640, -9999, 9999, 100, 20, 160),
        ],
        "reaparece": {"hunter1": (80, 400, 2, None)},
    },
    3: {
        "tema": "ciudad",
        "dy": 0,
        "camara": (0, -150, 1020, 600),
        "electrica": {"plataforma1": "hunter2", "plataforma2": "hunter3",
                      "plataforma3": "hunter4", "plataforma4": "hunter5"},
        # Nivel3.actualizar: los que caen al fondo vuelven a salir arriba a los 5 s.
        "reaparece": {
            "hunter8": (940, 0, 5, (-9999, 539, 790, 9999)),
            "hunter7": (940, 0, 5, (790, 539, 9999, 9999)),
            "hunter6": (540, 0, 5, (698, 539, 9999, 9999)),
            "hunter9": (540, 0, 5, (698, 539, 9999, 9999)),
        },
    },
    4: {
        "tema": "fabrica",
        "dy": 0,
        "camara": (0, 0, 640, 480),
        "electrica": {"plataforma1": "hunter1", "plataforma2": "hunter2",
                      "plataforma3": "hunter3"},
        "artillero": "hunter8",
    },
}

# Tramos de los originales que se cruzan de izquierda a derecha por el suelo (y = 580), para los
# niveles generados: nivel, x0, x1, dy y muros que se abren por abajo (nombre, nueva y final).
PIEZAS = [
    (1, 0, 780, 0, []),
    (1, 780, 1000, 0, []),
    (3, 0, 500, 0, []),
    (3, 500, 1020, 0, [("pared3", 470)]),
    (4, 0, 640, 200, [("pared1", 320), ("pared3", 320)]),
]

IGNORAR = ("marco", "maps", "energia", "barra", "bateria", "pixel", "bala", "fuego", "set",
           "cielo", "fondo", "nube", "bola", "mira", "cañon", "titulo", "start")


def num(texto):
    v = float(texto.replace(",", "."))
    return str(int(v)) if v == int(v) else f"{v:g}"


def f(texto):
    return float(texto.replace(",", "."))


def nivel(n):
    raiz = ET.parse(MAPAS / f"nivel{n}.xml").getroot()
    reglas = REGLAS[n]
    dy = reglas["dy"]
    x0, y0, x1, y1 = reglas["camara"]
    lineas = [f"nivel {n} {reglas['tema']} {x0} {y0 + dy} {x1} {y1 + dy}"]

    def y(v):
        return num(str(f(v) + dy))

    hunters = {o.get("Nombre") for o in raiz if o.get("Nombre", "").startswith("hunter")}
    for o in raiz:
        a = o.attrib
        nombre, tipo = a["Nombre"], a["Tipo"]
        if nombre.startswith(IGNORAR) and not nombre.startswith("set_"):
            continue
        x, py = num(a["PosicionX"]), y(a["PosicionY"])
        w, h = num(a.get("CuerpoAncho") or "0"), num(a.get("CuerpoAlto") or "0")
        choque = CHOQUE.get(a.get("Colision"), "")
        mueve = a.get("Movimento") == "True"
        if nombre == "hero":
            lineas.append(f"heroe {x} {py}")
        elif nombre.startswith("hunter"):
            v = num(a["Velocidad"])
            ini, dst = num(a["InicioX"]), num(a["DestinoX"])
            if not mueve:
                ini = dst = x
            grav = int(a["Gravedad"] == "True")
            espejo = int(a["SpriteEffects"] == "FlipHorizontally")
            lineas.append(f"hunter {nombre} {x} {py} {v} {ini} {dst} {grav} {espejo}")
            r = reglas.get("reaparece", {}).get(nombre)
            if r:
                zona = " ".join(str(z) for z in r[3]) if r[3] else ""
                lineas.append(f"reaparece {nombre} {r[0]} {r[1] + dy} {r[2]} {zona}".rstrip())
        elif nombre.startswith("kamikaze"):
            lineas.append(f"kamikaze {nombre} {x} {py} {num(a['Velocidad'])} "
                          f"{y(a['InicioY'])} {y(a['DestinoY'])}")
        elif nombre.startswith("mapa"):
            lineas.append(f"mapa {x} {py}")
        elif nombre.startswith("pila"):
            lineas.append(f"pila {x} {py}")
        elif nombre == "vortice":
            lineas.append(f"vortice {x} {py}")
        elif nombre.startswith("pajaro"):
            lineas.append(f"pajaro {x} {py} {num(a['Velocidad'])} {y(a['DestinoY'])}")
        elif nombre.startswith("fachada"):
            lineas.append(f"fachada {x} {py} {w} {h}")
        elif nombre.startswith(("montaña", "edificio")) or (tipo == "Grafico" and nombre.startswith("arbusto")):
            tinte = "{:02x}{:02x}{:02x}".format(int(a["ColorR"]), int(a["ColorG"]), int(a["ColorB"]))
            lineas.append(f"decor {nombre.rstrip('0123456789')} {x} {py} {w} {h} "
                          f"{num(a['ScrollHorizontal'])} {tinte}")
        elif nombre == "maquina":
            lineas.append(f"maquina {x} {py} {w} {h}")
        elif nombre.startswith("barril"):
            lineas.append(f"barril {nombre} {x} {py} {w} {h}")
        elif nombre.startswith(("bloque", "ladrillo")):
            empuja = " empuja" if nombre.startswith("bloque") else ""
            lineas.append(f"caja {nombre} {x} {py} {w} {h} {choque}{empuja}")
        elif choque and (tipo == "Plataforma" or nombre.startswith("plataforma")):
            extra = ""
            if mueve:
                extra += f" mueve {num(a['InicioX'])} {num(a['DestinoX'])} {num(a['Velocidad'])}"
            enlace = reglas.get("electrica", {}).get(nombre)
            if enlace:
                assert enlace in hunters, enlace
                extra += f" electrica {enlace}"
            lineas.append(f"solido {nombre} {x} {py} {w} {h} {choque}{extra}")
    for p in reglas.get("portales", []):
        lineas.append("portal " + " ".join(str(v) for v in p))
    if "artillero" in reglas:
        canon = next(o for o in raiz if o.get("Nombre") == "cañon").attrib
        mira = next(o for o in raiz if o.get("Nombre") == "mira").attrib
        lineas.append(f"canon {num(canon['PosicionX'])} {y(canon['PosicionY'])} "
                      f"{num(mira['PosicionX'])} {y(mira['PosicionY'])} {reglas['artillero']}")
    return lineas


def main():
    salida = [
        "# The Electric Eel Attack (2011): los cuatro niveles originales, un objeto por línea.",
        "# Generado por tools/niveles/the-electric-eel-attack.py desde los mapas XML del original.",
        "# Unidades: píxeles del original (pantalla de 640x480); la colección los dibuja x1,125",
        "# con una cámara que sigue a Yerko dentro del rectángulo de `nivel`.",
        "#",
        "# nivel N tema x0 y0 x1 y1           cámara",
        "# heroe x y                          esquina de Yerko (40x40)",
        "# solido nombre x y w h S|L|T|I [mueve x0 x1 v] [electrica hunter]",
        "#   S: se pisa desde arriba, L: muro, T: todo, I: techo. Los «pared» frenan las balas.",
        "# caja nombre x y w h choque [empuja]   bloque con gravedad",
        "# hunter nombre x y v x0 x1 gravedad espejo   anguila que patrulla (40x30)",
        "# reaparece hunter x y segundos [zona x0 y0 x1 y1]",
        "# kamikaze nombre x y v y0 y1        anguila que sube y baja (20x40)",
        "# mapa x y · pila x y · vortice x y · pajaro x y v y_destino · fachada x y w h",
        "# decor tipo x y w h paralaje rrggbb · portal x0 y0 x1 y1 x y · maquina x y w h",
        "# barril nombre x y w h · canon x y mira_x mira_y artillero",
        "",
    ]
    for n in range(1, 5):
        salida += nivel(n) + [""]
    salida += [
        "# Piezas de los niveles generados: tramos de los originales que se cruzan por el suelo.",
        "# pieza nivel x0 x1 dy [abre muro y_final]...",
    ]
    for n, x0, x1, dy, abre in PIEZAS:
        extra = "".join(f" abre {m} {yf}" for m, yf in abre)
        salida.append(f"pieza {n} {x0} {x1} {dy}{extra}")
    SALIDA.parent.mkdir(parents=True, exist_ok=True)
    SALIDA.write_text("\n".join(salida) + "\n", encoding="utf-8")
    print(f"{SALIDA.relative_to(RAIZ)}: {len(salida)} líneas")


if __name__ == "__main__":
    main()
