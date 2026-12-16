// Los juegos de la colección, en el orden del menú (por año, como el museo). Cada módulo es un
// juego: su ficha (FICHA) y su partida sin fin.

mod da_car;
mod go_ball;
mod iman;
mod neuro_battle;
mod one_button_prototype;
mod proyecto_nutria;
mod que_no_caiga;
mod retro_penal;
mod super_happy_jump;
mod the_electric_eel_attack;
mod the_meaning_of_christmas;

use crate::comun::Ficha;

pub static LISTA: &[Ficha] = &[
    proyecto_nutria::FICHA,
    iman::FICHA,
    the_electric_eel_attack::FICHA,
    go_ball::FICHA,
    the_meaning_of_christmas::FICHA,
    super_happy_jump::FICHA,
    que_no_caiga::FICHA,
    retro_penal::FICHA,
    one_button_prototype::FICHA,
    neuro_battle::FICHA,
    da_car::FICHA,
];
