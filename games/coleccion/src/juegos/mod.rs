// Los juegos de la colección, en el orden del menú. Cada módulo es un juego: su ficha (FICHA) y su
// partida sin fin.

mod da_car;
mod go_ball;
mod one_button_prototype;
mod proyecto_nutria;
mod que_no_caiga;
mod retro_penal;
mod super_happy_jump;
mod iman;
mod neuro_battle;

use crate::comun::Ficha;

pub const LISTA: &[Ficha] = &[super_happy_jump::FICHA, da_car::FICHA, go_ball::FICHA];
pub const LISTA: &[Ficha] = &[super_happy_jump::FICHA, iman::FICHA, neuro_battle::FICHA];
pub const LISTA: &[Ficha] = &[super_happy_jump::FICHA, one_button_prototype::FICHA, proyecto_nutria::FICHA];
pub const LISTA: &[Ficha] = &[super_happy_jump::FICHA, da_car::FICHA, go_ball::FICHA, que_no_caiga::FICHA, retro_penal::FICHA];
mod the_electric_eel_attack;
mod the_meaning_of_christmas;
pub const LISTA: &[Ficha] = &[
    super_happy_jump::FICHA,
    da_car::FICHA,
    go_ball::FICHA,
    the_electric_eel_attack::FICHA,
    the_meaning_of_christmas::FICHA,
];
