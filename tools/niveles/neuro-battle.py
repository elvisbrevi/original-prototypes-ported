"""Saca el nivel de Neuro Battle (la escena 2 de games/neuro-battle/assets/escena.json) para el
Museo Infinito: games/coleccion/niveles/neuro-battle.txt.

Uso (desde la raíz del repo): python3 -I tools/niveles/neuro-battle.py

Todo en unidades de Unity, con y hacia arriba. Líneas:
  arena x0 y0 x1 y1          el interior de las paredes
  jugador x y                la neurona_base
  neurona tipo x y           las neuronas sueltas de la escena (basica, larga, ataque, defensa)
  enemigo x y vida           el enemigo que clonan los generadores
  generador x y segundos     los GeneradorVitaminas y cada cuánto clonan
  aparicion tipo ...         la lista de Aparicion, en orden
"""

import json
import math
import pathlib

RAIZ = pathlib.Path(__file__).resolve().parents[2]
datos = json.loads((RAIZ / "games/neuro-battle/assets/escena.json").read_text())
escena = datos["escenas"][2]
por_id = {o["id"]: o for o in escena}


def mundo(o, p=(0.0, 0.0)):
    """Un punto local de `o` en el mundo (posición, rotación en z y escala de cada padre)."""
    while o is not None:
        x, y = o["posicion"][:2]
        sx, sy = o["escala"][:2]
        q = o["rotacion"]
        a = 2 * math.atan2(q[2], q[3])
        px, py = p[0] * sx, p[1] * sy
        p = (x + math.cos(a) * px - math.sin(a) * py, y + math.sin(a) * px + math.cos(a) * py)
        o = por_id.get(o["padre"])
    return p


def script(o, nombre):
    return next((c for c in o["componentes"] if c.get("script") == nombre), None)


lineas = ["# generado por tools/niveles/neuro-battle.py desde games/neuro-battle/assets/escena.json"]
jugador = next(o for o in escena if o["nombre"] == "neurona_base")
jx, jy = mundo(jugador)

# Las paredes (capa Background): las verticales a cada lado del jugador y las horizontales arriba y
# abajo; el interior va del borde de adentro de unas al de las otras.
izq, der, abajo, arriba = [], [], [], []
for o in escena:
    for c in o["componentes"]:
        if c.get("tipo") == "BoxCollider2D" and o.get("capa") == 8:
            (cx, cy), (w, h) = c["centro"], c["tamano"]
            pts = [mundo(o, (cx + dx * w / 2, cy + dy * h / 2)) for dx in (-1, 1) for dy in (-1, 1)]
            x0, x1 = min(p[0] for p in pts), max(p[0] for p in pts)
            y0, y1 = min(p[1] for p in pts), max(p[1] for p in pts)
            if y1 - y0 > x1 - x0:
                (izq if x1 < jx else der).append((x0, x1))
            elif x1 - x0 > y1 - y0:
                (abajo if y1 < jy else arriba).append((y0, y1))
arena = (max(x1 for _, x1 in izq), max(y1 for _, y1 in abajo),
         min(x0 for x0, _ in der), min(y0 for y0, _ in arriba))
lineas.append("arena %.2f %.2f %.2f %.2f" % arena)
lineas.append("jugador %.2f %.2f" % (jx, jy))
for o in escena:
    if o["padre"] is None and o["nombre"].startswith("neurona_") and o is not jugador:
        lineas.append("neurona %s %.2f %.2f" % ((o["nombre"][len("neurona_"):],) + mundo(o)))
for o in escena:
    if (s := script(o, "muerte_enemigo")) is not None:
        lineas.append("enemigo %.2f %.2f %g" % (mundo(o) + (s["campos"]["vida"],)))
for o in escena:
    if (s := script(o, "GeneradorVitaminas")) is not None:
        lineas.append("generador %.2f %.2f %d" % (mundo(o) + (s["campos"]["tiempoLanzar"],)))
for o in escena:
    if (s := script(o, "Aparicion")) is not None:
        tipos = [n["prefab"][len("neurona_"):] for n in s["campos"]["neuronas"]]
        lineas.append("aparicion " + " ".join(tipos))

salida = RAIZ / "games/coleccion/niveles/neuro-battle.txt"
salida.parent.mkdir(exist_ok=True)
salida.write_text("\n".join(lineas) + "\n")
print(salida)
