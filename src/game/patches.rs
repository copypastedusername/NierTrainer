// Verified NieR:Automata byte patches (14 patches, 20 parts including 2 optional Godmode parts).

use serde::Serialize;

use super::mem::{hex_bytes, pattern};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum PatchId {
    DoubleJump = 0,
    AirDash,
    PodCooldown,
    MenuAnywhere,
    FastDrownWarp,
    PascalAI,
    SaveAnywhere,
    InfConsumables,
    InfBuffs,
    Godmode,
    NoCollision,
    KeepSlowWalk,
    A2InfBerserk,
    FreeFly,
}

pub const PATCH_COUNT: usize = 14;

pub const ALL_PATCHES: [PatchId; PATCH_COUNT] = [
    PatchId::DoubleJump,
    PatchId::AirDash,
    PatchId::PodCooldown,
    PatchId::MenuAnywhere,
    PatchId::FastDrownWarp,
    PatchId::PascalAI,
    PatchId::SaveAnywhere,
    PatchId::InfConsumables,
    PatchId::InfBuffs,
    PatchId::Godmode,
    PatchId::NoCollision,
    PatchId::KeepSlowWalk,
    PatchId::A2InfBerserk,
    PatchId::FreeFly,
];

impl PatchId {
    pub fn id(self) -> &'static str {
        match self {
            PatchId::DoubleJump => "double_jump",
            PatchId::AirDash => "air_dash",
            PatchId::PodCooldown => "pod_cooldown",
            PatchId::MenuAnywhere => "menu_anywhere",
            PatchId::FastDrownWarp => "fast_drown_warp",
            PatchId::PascalAI => "pascal_ai",
            PatchId::SaveAnywhere => "save_anywhere",
            PatchId::InfConsumables => "inf_consumables",
            PatchId::InfBuffs => "inf_buffs",
            PatchId::Godmode => "godmode",
            PatchId::NoCollision => "no_collision",
            PatchId::KeepSlowWalk => "keep_slow_walk",
            PatchId::A2InfBerserk => "a2_inf_berserk",
            PatchId::FreeFly => "free_fly",
        }
    }

    pub fn from_id(s: &str) -> Option<Self> {
        ALL_PATCHES.iter().copied().find(|p| p.id() == s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PatchState {
    Unresolved,
    Off,
    On,
    Missing,
}

impl PatchState {
    pub fn diag_name(self) -> &'static str {
        match self {
            PatchState::On => "ON",
            PatchState::Off => "OFF",
            PatchState::Missing => "MISSING",
            PatchState::Unresolved => "N/A",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PatchPart {
    pub sig: &'static str,
    pub skip: usize,
    pub old_off: usize,
    pub orig: Vec<Option<u8>>,
    pub patched: Vec<u8>,
    pub addr: usize,
    pub saved: Vec<u8>,
    pub optional: bool,
}

#[derive(Debug, Clone)]
pub struct Patch {
    pub id: PatchId,
    pub name: &'static str,
    pub parts: Vec<PatchPart>,
    pub state: PatchState,
}

pub const MENU_PARTS_SIG: &str =
    "8B 05 ?? ?? ?? ?? A9 00 00 00 60 0F 85 1E 01 00 00 0F BA E0 0D 0F 82 14 01 00 00 \
     8B 0D ?? ?? ?? ?? 0F BA E1 17 0F 82 04 01 00 00";

fn sig(
    sig: &'static str,
    skip: usize,
    old_off: usize,
    orig: &str,
    patched: &str,
) -> PatchPart {
    PatchPart {
        sig,
        skip,
        old_off,
        orig: pattern(orig),
        patched: hex_bytes(patched),
        addr: 0,
        saved: Vec::new(),
        optional: false,
    }
}

fn optional(mut p: PatchPart) -> PatchPart {
    p.optional = true;
    p
}

pub fn default_patches() -> [Patch; PATCH_COUNT] {
    [
        Patch {
            id: PatchId::DoubleJump,
            name: "double jump",
            parts: vec![sig(
                "83 BB 70 06 00 00 05 75 0D 0F 2F B3 90 1A 00 00 0F 82 ?? ?? ?? ?? 83 BB A8 14 00 00 02 0F 8D",
                22,
                0x47E251,
                "83 BB A8 14 00 00 02",
                "83 BB A8 14 00 00 7F",
            )],
            state: PatchState::Unresolved,
        },
        Patch {
            id: PatchId::AirDash,
            name: "air dash",
            parts: vec![sig(
                "39 83 10 07 01 00 75 1E 39 83 98 0A 01 00 0F 85 ?? ?? ?? ?? 39 83 A4 14 00 00",
                6,
                0x47E37B,
                "75 1E",
                "EB 1E",
            )],
            state: PatchState::Unresolved,
        },
        Patch {
            id: PatchId::PodCooldown,
            name: "pod cooldown",
            parts: vec![sig(
                "0F C6 C0 00 F3 0F 11 84 C3 34 6A 01 00 F3 0F 11 84 C3 30 6A 01 00 41 83 FF 01",
                4,
                0x4FAFFD,
                "F3 0F 11 84 C3 34 6A 01 00",
                "90 90 90 90 90 90 90 90 90",
            )],
            state: PatchState::Unresolved,
        },
        Patch {
            id: PatchId::MenuAnywhere,
            name: "menu anywhere",
            parts: vec![
                sig(
                    "85 C0 74 14 48 8B 03 48 8B CB FF 90 50 03 00 00 85 C0 74 04 33 C9 EB 05 B9 04 00 00 00",
                    2,
                    0x839342,
                    "74 14",
                    "90 90",
                ),
                sig(
                    MENU_PARTS_SIG,
                    37,
                    0x83924E,
                    "0F 82 04 01 00 00",
                    "90 90 90 90 90 90",
                ),
                sig(
                    MENU_PARTS_SIG,
                    21,
                    0x83923E,
                    "0F 82 14 01 00 00",
                    "90 90 90 90 90 90",
                ),
                sig(
                    MENU_PARTS_SIG,
                    11,
                    0x839234,
                    "0F 85 1E 01 00 00",
                    "90 90 90 90 90 90",
                ),
            ],
            state: PatchState::Unresolved,
        },
        Patch {
            id: PatchId::FastDrownWarp,
            name: "fast drown recovery",
            parts: vec![sig(
                "48 8B CF E8 ?? ?? ?? ?? E9 E0 35 00 00 48 8B CF E8 ?? ?? ?? ?? E9 D3 35 00 00 \
                 48 8B CF E8 ?? ?? ?? ?? E9 C6 35 00 00",
                0x10,
                0x503A12,
                "E8 ?? ?? ?? ??",
                "EB 2F 90 90 90",
            )],
            state: PatchState::Unresolved,
        },
        Patch {
            id: PatchId::PascalAI,
            name: "pascal ai",
            parts: vec![sig(
                "E9 48 07 00 00 48 8B CF E8 ?? ?? ?? ?? F6 87 C4 05 00 00 02 0F 85 33 07 00 00",
                8,
                0x7125AF,
                "E8 ?? ?? ?? ??",
                "90 90 90 90 90",
            )],
            state: PatchState::Unresolved,
        },
        Patch {
            id: PatchId::SaveAnywhere,
            name: "save anywhere",
            parts: vec![sig(
                "81 79 08 9E 45 BC 6F 0F 94 C0 C3",
                7,
                0x38C7C7,
                "0F 94 C0",
                "B0 01 90",
            )],
            state: PatchState::Unresolved,
        },
        Patch {
            id: PatchId::InfConsumables,
            name: "consumables",
            parts: vec![
                sig(
                    "81 B8 EC 7F 00 00 FF E0 F5 05 76 0A C7 80 EC 7F 00 00 FF E0 F5 05 41 B8 FF FF FF FF 8B D3 48 8B CD E8",
                    22,
                    0x84410C,
                    "41 B8 FF FF FF FF",
                    "45 31 C0 90 90 90",
                ),
                sig(
                    "4F 30 75 04 48 89 5F 30 BA 2C 01 00 00 48 8D 0D ?? ?? ?? ?? 41 B8 FF FF FF FF E8",
                    20,
                    0x7D604D,
                    "41 B8 FF FF FF FF",
                    "45 31 C0 90 90 90",
                ),
            ],
            state: PatchState::Unresolved,
        },
        Patch {
            id: PatchId::InfBuffs,
            name: "buffs",
            parts: vec![sig(
                "48 8B C4 55 48 8D 68 98 48 81 EC 60 01 00 00 48 C7 44 24 28",
                0,
                0x519DC0,
                "48 8B C4",
                "C3 90 90",
            )],
            state: PatchState::Unresolved,
        },
        Patch {
            id: PatchId::Godmode,
            name: "godmode",
            parts: vec![
                sig(
                    "29 BB 68 06 01 00 8B 83 68 06 01 00 79 0A",
                    0,
                    0x432F18,
                    "29 BB 68 06 01 00",
                    "31 C0 90 90 90 90",
                ),
                optional(sig(
                    "29 BB 68 06 01 00 8B 83 68 06 01 00 79 0C",
                    0,
                    0,
                    "29 BB 68 06 01 00",
                    "31 C0 90 90 90 90",
                )),
                optional(sig(
                    "84 DB 0F 84 CE 00 00 00 BA CB E3 94 D6 48 8D 4C 24 38 E8 ?? ?? ?? ?? 44 89 74 24 48",
                    8,
                    0,
                    "BA CB E3 94 D6",
                    "E9 28 00 00 00",
                )),
            ],
            state: PatchState::Unresolved,
        },
        Patch {
            id: PatchId::NoCollision,
            name: "no collision",
            parts: vec![sig(
                "F6 83 84 08 00 00 40 41 BD 01 00 00 00 75 1A 44 39 A3 E0 14 00 00",
                7,
                0x4E1431,
                "41 BD 01 00 00 00",
                "41 BD 00 00 00 00",
            )],
            state: PatchState::Unresolved,
        },
        Patch {
            id: PatchId::KeepSlowWalk,
            name: "keep slow walk",
            parts: vec![sig(
                "48 3B DD 74 53 0F 1F 80 00 00 00 00",
                3,
                0x34A4F7,
                "74 53",
                "EB 53",
            )],
            state: PatchState::Unresolved,
        },
        Patch {
            id: PatchId::A2InfBerserk,
            name: "a2 infinite berserk",
            parts: vec![sig(
                "83 BF C8 6F 01 00 00 0F 84 BD 00 00 00 F7 05 ?? ?? ?? ?? 00 40 00 00 0F 85 AD 00 00 00 0F 2F BF CC 6F 01 00",
                7,
                0,
                "0F 84 BD 00 00 00",
                "E9 BE 00 00 00 90",
            )],
            state: PatchState::Unresolved,
        },
        Patch {
            id: PatchId::FreeFly,
            name: "free fly",
            parts: vec![sig(
                "F3 0F 10 87 94 14 00 00 F3 0F 10 8F 84 04 01 00 F3 0F 59 8F 70 14 00 00 F3 0F 5C C1 F3 0F 11 87 94 14 00 00",
                24,
                0,
                "F3 0F 5C C1",
                "90 90 90 90",
            )],
            state: PatchState::Unresolved,
        },
    ]
}
