//! Switch 2 edition data

use recordkeeper_macros::SaveBin;

#[derive(SaveBin, Clone, Debug)]
pub struct S2eData {
    // if this is false, the whole section below is zeroed out
    // so fields must accept zero values
    // TODO: test whether setting this to false causes switch 2 to reset progress
    pub init: bool,

    #[loc(0x4)]
    pub vault_missions: [Mission; 18],

    _pad: [u8; 8], // probably
    _unk: [u8; 256],

    #[loc(0x1e4)] // assert
    build_crafter_levels: [u8; 17],

    #[loc(0x330)]
    pub build_crafter_points: u32,
}

#[derive(SaveBin, Clone, Debug)]
#[size(12)]
pub struct Mission {
    rank: u32,
    pub high_score: u32,
    // (guess) 1 for the menu missions, 0 for the ascension quest mission
    seen: bool,
    // maybe initial rewards?
    _b: bool,
    _c: bool,
    _d: bool,
}

#[derive(SaveBin, Clone, Debug)]
pub struct BuildCrafter {}
