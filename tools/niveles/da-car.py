"""Extrae la carrera "InGame" de Da Car (games/da-car/assets/data.js, el proyecto de Construct 2)
a games/coleccion/niveles/da-car.txt, en coordenadas de la colección.

Uso: python3 -I tools/niveles/da-car.py

La pantalla original es de 800 x 450; en la colección todo se escala por 1.2 (960 x 540) y se
corre en y para que el suelo quede en y = 470. Los cerros son los cuatro moldes Cerro1..Cerro4
(fuera de la pantalla en el layout) con la parte de arriba de su polígono de colisión; durante la
carrera se clonan delante de la moto según las reglas del grupo "Spawn".
"""

import json
import os
import re

RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DATA = os.path.join(RAIZ, "games", "da-car", "assets", "data.js")
SALIDA = os.path.join(RAIZ, "games", "coleccion", "niveles", "da-car.txt")

E = 1.2
SUELO = 470.0

# Tipos de objeto (reference/nombres.json).
T_SUELO, T_MOTO, T_SPAWN, T_META = 0, 4, 8, 14
T_CERROS = [9, 10, 11, 12]


def r(v):
    return round(v, 1)


def perfil(poligono):
    """Lo de arriba de un polígono (x, y normalizados): el camino entre las dos esquinas de la
    base que no pasa por la base, de izquierda a derecha."""
    n = len(poligono)
    base = max(p[1] for p in poligono)
    abajo = [i for i, p in enumerate(poligono) if p[1] > base - 0.05]
    izq = min(abajo, key=lambda i: poligono[i][0])
    der = max(abajo, key=lambda i: poligono[i][0])
    for paso in (1, -1):
        camino, i = [izq], izq
        while i != der:
            i = (i + paso) % n
            camino.append(i)
        if all(j == izq or j == der or j not in abajo for j in camino):
            puntos = [poligono[j] for j in camino]
            assert all(a[0] < b[0] for a, b in zip(puntos, puntos[1:])), puntos
            return puntos
    raise SystemExit("cerro sin perfil")


def main():
    proyecto = json.load(open(DATA, encoding="utf-8-sig"))["project"]
    tipos, layout, hojas = proyecto[3], proyecto[5][0], proyecto[6]
    instancias = [i for capa in layout[6] for i in capa[14]]

    def de(tipo):
        return [i[0] for i in instancias if i[1] == tipo]

    # Lo de arriba del suelo: y - origen * alto.
    cuadro = tipos[T_SUELO][7][0][7][0]
    s = de(T_SUELO)[0]
    tope = s[1] - cuadro[8] * s[4]

    def y(v):
        return r((v - tope) * E + SUELO)

    hoja = json.dumps(hojas)
    distancia = next(v[3] for v in hojas[0][1] if v[1] == "DISTANCIASPAWN")
    meta = float(re.search(r"\[%d, \d+, null, \d+, false, \[\[0, \[0, (\d+)\]\]\]\]" % T_META, hoja).group(1))
    fin = float(re.search(r"\[8, 5\], \[7, \[0, (\d+)\]\]", hoja).group(1))

    lineas = [
        '# Da Car, carrera "InGame" (2015). Generado por tools/niveles/da-car.py desde',
        "# games/da-car/assets/data.js. Coordenadas de la colección: x * 1.2; y * 1.2 con el",
        "# suelo en y = 470. Un objeto por línea:",
        "#   suelo y                 altura del llano",
        "#   moto x                  centro de la moto al largar",
        "#   spawn x                 marcas de spawn: cuando la moto las pasa por `distancia`,",
        "#                           cada cerro tira round(random(0, 4)) y sale si saca su número",
        "#   distancia d             DISTANCIASPAWN: el cerro nace a esa distancia delante",
        "#   fin x                   con la moto pasada de x se borran los spawns",
        "#   meta x                  línea de meta",
        "#   cerro n x,y x,y ...     perfil del cerro n (x desde su centro, y absoluta)",
        f"suelo {SUELO}",
        f"moto {r(de(T_MOTO)[0][0] * E)}",
    ]
    lineas += [f"spawn {r(i[0] * E)}" for i in de(T_SPAWN)]
    lineas += [f"distancia {r(distancia * E)}", f"fin {r(fin * E)}", f"meta {r(meta * E)}"]
    for n, t in enumerate(T_CERROS, 1):
        cuadro = tipos[t][7][0][7][0]
        poligono = list(zip(cuadro[10][0::2], cuadro[10][1::2]))
        i = de(t)[0]
        w, h, cy = i[3], i[4], i[1]
        puntos = " ".join(f"{r(px * w * E)},{y(cy + py * h)}" for px, py in perfil(poligono))
        lineas.append(f"cerro {n} {puntos}")

    os.makedirs(os.path.dirname(SALIDA), exist_ok=True)
    with open(SALIDA, "w", encoding="utf-8") as f:
        f.write("\n".join(lineas) + "\n")
    print(f"{SALIDA}: {len(lineas)} líneas")


if __name__ == "__main__":
    main()
