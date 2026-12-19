// El sonido de la colección: la música de cada juego en loop y sus efectos, generados con
// ElevenLabs (games/coleccion/sonido.json) y convertidos con tools/sonido.sh. Los juegos los piden
// con comun::sonar y comun::sostener; aquí se cargan al entrar a un juego y se sueltan al salir.

use std::collections::HashMap;

use macroquad::audio::{
    PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound,
};
use museo::Preferencias;

use crate::comun;

/// La música va más baja que los efectos.
const CHANNELS: [&str; 2] = ["music_volume", "effects_volume"];

macro_rules! ogg {
    ($juego:literal, $nombre:literal) => {
        (
            $juego,
            $nombre,
            include_bytes!(concat!("../assets/sonido/", $juego, "/", $nombre, ".ogg")) as &[u8],
        )
    };
}

/// (juego, nombre, archivo): "menu" es el del menú; "musica" es la de cada juego.
static ARCHIVOS: &[(&str, &str, &[u8])] = &[
    ogg!("menu", "musica"),
    ogg!("menu", "confirmar"),
    ogg!("menu", "volver"),
    ogg!("menu", "pausa"),
    ogg!("menu", "reanudar"),
    ogg!("menu", "elegir"),
    ogg!("menu", "tecla"),
    ogg!("menu", "fin"),
    ogg!("menu", "record"),
    ogg!("super-happy-jump", "musica"),
    ogg!("super-happy-jump", "doble_salto"),
    ogg!("super-happy-jump", "salto"),
    ogg!("super-happy-jump", "moneda"),
    ogg!("super-happy-jump", "choque"),
    ogg!("que-no-caiga", "musica"),
    ogg!("que-no-caiga", "patada"),
    ogg!("que-no-caiga", "caida"),
    ogg!("que-no-caiga", "explosion"),
    ogg!("retro-penal", "musica"),
    ogg!("retro-penal", "poste"),
    ogg!("retro-penal", "tiro"),
    ogg!("retro-penal", "gol"),
    ogg!("retro-penal", "atajada"),
    ogg!("retro-penal", "afuera"),
    ogg!("retro-penal", "publico_poste"),
    ogg!("da-car", "musica"),
    ogg!("da-car", "motor"),
    ogg!("da-car", "choque"),
    ogg!("da-car", "meta"),
    ogg!("go-ball", "musica"),
    ogg!("go-ball", "salto"),
    ogg!("go-ball", "caja"),
    ogg!("go-ball", "explosion"),
    ogg!("go-ball", "objetivo"),
    ogg!("iman", "musica"),
    ogg!("iman", "salto"),
    ogg!("iman", "iman"),
    ogg!("iman", "metal"),
    ogg!("iman", "salida"),
    ogg!("the-electric-eel-attack", "musica"),
    ogg!("the-electric-eel-attack", "salto"),
    ogg!("the-electric-eel-attack", "disparo"),
    ogg!("the-electric-eel-attack", "electricidad"),
    ogg!("the-electric-eel-attack", "mapa"),
    ogg!("the-electric-eel-attack", "vortice"),
    ogg!("the-electric-eel-attack", "anguila"),
    ogg!("neuro-battle", "musica"),
    ogg!("neuro-battle", "union"),
    ogg!("neuro-battle", "disparo"),
    ogg!("neuro-battle", "virus"),
    ogg!("the-meaning-of-christmas", "musica"),
    ogg!("the-meaning-of-christmas", "regalo"),
    ogg!("the-meaning-of-christmas", "fuego"),
    ogg!("the-meaning-of-christmas", "dinero"),
    ogg!("the-meaning-of-christmas", "pile"),
    ogg!("one-button-prototype", "musica"),
    ogg!("one-button-prototype", "salto"),
    ogg!("one-button-prototype", "estrella"),
    ogg!("one-button-prototype", "muerte"),
    ogg!("proyecto-nutria", "musica"),
    ogg!("proyecto-nutria", "salto"),
    ogg!("proyecto-nutria", "disparo"),
    ogg!("proyecto-nutria", "gallina"),
    ogg!("proyecto-nutria", "dano"),
];

async fn cargar(juego: &str) -> HashMap<&'static str, Sound> {
    let mut sonidos = HashMap::new();
    for (j, nombre, datos) in ARCHIVOS.iter().filter(|(j, _, _)| *j == juego) {
        let sonido = load_sound_from_bytes(datos).await;
        sonidos.insert(
            *nombre,
            sonido.unwrap_or_else(|_| panic!("{j}/{nombre}.ogg")),
        );
    }
    sonidos
}

pub struct Sonido {
    /// Se apaga y se prende con la tecla M; se recuerda entre partidas.
    activo: bool,
    levels: [i32; 2],
    paused: bool,
    gain: f32,
    menu: HashMap<&'static str, Sound>,
    /// Los del juego que se está jugando (vacío en el menú).
    juego: HashMap<&'static str, Sound>,
    /// Los efectos continuos que suenan ahora.
    continuos: Vec<&'static str>,
}

impl Sonido {
    pub async fn nuevo(preferencias: &Preferencias) -> Self {
        let sonido = Self {
            levels: [
                preferencias.leer_entero(CHANNELS[0], 45).clamp(0, 100),
                preferencias.leer_entero(CHANNELS[1], 85).clamp(0, 100),
            ],
            paused: false,
            gain: 0.,
            activo: preferencias.leer_entero("sonido", 1) != 0,
            menu: cargar("menu").await,
            juego: HashMap::new(),
            continuos: Vec::new(),
        };
        sonido.tocar_musica();
        sonido
    }

    fn musica(&self) -> Option<&Sound> {
        let de = if self.juego.is_empty() {
            &self.menu
        } else {
            &self.juego
        };
        de.get("musica")
    }

    fn tocar_musica(&self) {
        if let Some(musica) = self.musica() {
            let params = PlaySoundParams {
                looped: true,
                volume: self.gain,
            };
            play_sound(musica, params);
        }
    }

    fn callar(&mut self) {
        if let Some(musica) = self.musica() {
            stop_sound(musica);
        }
        self.callar_continuos();
    }

    /// Entra a un juego (o vuelve al menú con None): suelta los sonidos del anterior y carga los
    /// del nuevo.
    pub async fn cambiar(&mut self, juego: Option<&str>) {
        self.callar();
        self.paused = false;
        self.gain = 0.;
        self.juego = match juego {
            Some(slug) => cargar(slug).await,
            None => HashMap::new(),
        };
        comun::pedidos();
        self.tocar_musica();
    }

    fn music_gain(&self) -> f32 {
        self.levels[0] as f32 * if self.paused { 0.003 } else { 0.01 }
    }

    fn effect_gain(&self) -> f32 {
        self.levels[1] as f32 / 100.
    }

    // Follow the music slider and duck the score under a menu transition.
    // Muting keeps the loop at its current position instead of replaying the opening.
    pub fn mix(&mut self, dt: f32, switching: bool) {
        let target = if switching || !self.activo {
            0.
        } else {
            self.music_gain()
        };
        if self.gain == target {
            return;
        }
        let rate = if switching { 52. } else { 24. };
        self.gain = target + (self.gain - target) * (-dt * rate).exp();
        if (self.gain - target).abs() < 0.001 {
            self.gain = target;
        }
        if let Some(song) = self.musica() {
            set_sound_volume(song, self.gain);
        }
    }

    pub fn pause(&mut self, paused: bool) {
        self.paused = paused;
        if paused {
            self.callar_continuos();
        }
    }

    pub fn level(&self, channel: usize) -> i32 {
        self.levels[channel]
    }

    pub fn adjust(&mut self, channel: usize, value: i32, prefs: &Preferencias) {
        let value = value.clamp(0, 100);
        if value != self.levels[channel] {
            self.levels[channel] = value;
            prefs.guardar_entero(CHANNELS[channel], value);
        }
    }

    pub fn activo(&self) -> bool {
        self.activo
    }

    pub fn alternar(&mut self, preferencias: &Preferencias) {
        if self.activo {
            self.callar_continuos();
            for (name, sound) in self.menu.iter().chain(&self.juego) {
                if *name != "musica" {
                    stop_sound(sound);
                }
            }
        }
        self.activo = !self.activo;
        preferencias.guardar_entero("sonido", self.activo as i32);
    }

    /// Un efecto del juego o, si no lo tiene, del menú.
    pub fn efecto(&self, nombre: &str) {
        let sonido = self.juego.get(nombre).or_else(|| self.menu.get(nombre));
        if let Some(sonido) = sonido.filter(|_| self.activo) {
            play_sound(
                sonido,
                PlaySoundParams {
                    looped: false,
                    volume: self.effect_gain(),
                },
            );
        }
    }

    /// Toca lo que pidieron los juegos. Los continuos solo se renuevan si en este frame corrió
    /// algún paso de lógica: sin pasos nadie los volvió a pedir, pero tienen que seguir sonando.
    pub fn tocar_pedidos(&mut self, hubo_pasos: bool) {
        let (sueltos, continuos) = comun::pedidos();
        for nombre in sueltos {
            self.efecto(nombre);
        }
        if !hubo_pasos || !self.activo {
            return;
        }
        for nombre in self.continuos.iter().filter(|n| !continuos.contains(n)) {
            if let Some(sonido) = self.juego.get(nombre) {
                stop_sound(sonido);
            }
        }
        for nombre in continuos.iter().filter(|n| !self.continuos.contains(n)) {
            if let Some(sonido) = self.juego.get(nombre).filter(|_| self.activo) {
                play_sound(
                    sonido,
                    PlaySoundParams {
                        looped: true,
                        volume: self.effect_gain() * 0.65,
                    },
                );
            }
        }
        self.continuos = continuos;
    }

    pub fn callar_continuos(&mut self) {
        for nombre in self.continuos.drain(..) {
            if let Some(sonido) = self.juego.get(nombre) {
                stop_sound(sonido);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn takeoffs_request_each_games_own_jump_sound() {
        let mut cues = std::collections::HashSet::new();
        let jump = comun::Entrada {
            b: true,
            b_pulsado: true,
            ..Default::default()
        };
        for slug in [
            "iman",
            "go-ball",
            "proyecto-nutria",
            "the-electric-eel-attack",
            "one-button-prototype",
            "super-happy-jump",
        ] {
            let game = crate::juegos::LISTA
                .iter()
                .find(|g| g.slug == slug)
                .unwrap();
            let mut session = (game.nuevo)();
            for _ in 0..40 {
                session.paso(&Default::default());
            }
            comun::pedidos();
            let mut check = |event| {
                session.paso(&jump);
                assert!(comun::pedidos().0.contains(&event), "{slug}/{event}");
                let (_, _, bytes) = ARCHIVOS
                    .iter()
                    .find(|&&(g, name, _)| g == slug && name == event)
                    .unwrap();
                assert!(cues.insert(bytes), "duplicate cue for {slug}/{event}");
                session.paso(&Default::default());
                assert!(!comun::pedidos().0.contains(&event));
            };
            check("salto");
            if slug == "super-happy-jump" {
                check("doble_salto");
            }
        }
    }

    #[test]
    fn each_exhibit_has_a_unique_soundtrack_and_valid_assets() {
        let mut files = std::collections::HashSet::new();
        for &(game, event, bytes) in ARCHIVOS {
            assert!(files.insert((game, event)));
            assert!(
                bytes.starts_with(b"OggS") && bytes.len() > 3500,
                "{game}/{event}"
            );
        }
        for game in crate::juegos::LISTA.iter().map(|f| f.slug).chain(["menu"]) {
            assert!(files.contains(&(game, "musica")));
        }
        assert_eq!(files.len(), 64);
    }
}
