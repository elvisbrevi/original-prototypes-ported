// Los juegos de la colección, en el orden del menú. Cada módulo es un juego: su ficha (FICHA) y su
// partida sin fin.

mod da_car;
mod go_ball;
mod super_happy_jump;

use crate::comun::Ficha;

pub const LISTA: &[Ficha] = &[super_happy_jump::FICHA, da_car::FICHA, go_ball::FICHA];
