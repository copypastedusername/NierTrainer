#![recursion_limit = "256"]

pub mod catalog;
pub mod chips;
pub mod crash_watch;
pub mod game;
pub mod hotkeys;
pub mod inventory;
pub mod ipc;
pub mod items;
pub mod live_inventory;
pub mod log;
pub mod names_ru;
pub mod saves;
pub mod storage;
pub mod update;
pub mod version;
pub mod warps;
pub mod waypoints;
pub mod webview2;

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::catalog::{self, ItemCategory};
    use crate::chips;
    use crate::game::asm::Asm;
    use crate::game::damage::{
        emit_damage_cave, ANIMALS_AOB, ANIMALS_CODE, ANIMALS_LEFT_AOB, ANIMALS_ORIG,
        KILL_DAMAGE_ANIMALS, KILL_DAMAGE_ROBOTS, ROBOTS_AOB, ROBOTS_CODE, ROBOTS_LEFT_AOB,
        ROBOTS_ORIG,
    };
    use crate::game::extras::{
        emit_time_scale_cave, CHIP_CAP_BITMASK_REF_SIG, POD_LEVELS_CHECK_SIG, TIME_GET_DT_SIG,
        TIME_UPDATE_LEFT_SIG, TIME_UPDATE_ORIG, TIME_UPDATE_SIG,
    };
    use crate::game::mem::{pattern, ExecRegion, ModuleSnapshot};
    use crate::game::patches::{default_patches, PatchId, PATCH_COUNT};
    use crate::game::player::{CAMERA_PAIR_SIG, PLAYER_GETTER_SIG, RESOLVER_SIG as PLAYER_RESOLVER_SIG};
    use crate::game::progress::SET_LEVEL_SIG;
    use crate::game::trial::{
        emit_kill_pass, CLASS_CAST_SIG, DIE_SIG, HOOK_LEFT_SIG, HOOK_ORIG, HOOK_SIG, KILL_FN_SIG,
        PUMP_LEFT_SIG, PUMP_ORIG, PUMP_SIG, RESOLVER_SIG as TRIAL_RESOLVER_SIG,
    };
    use crate::game::FUNDS_CODE_SIG;
    use crate::inventory::{
        InventoryView, BLOCK_SIZE, CHIPS_AT, CHIP_CAPACITY_AT, CHIP_MAX_WEIGHT, PODS_AT,
        SAFE_WEAPON_SLOTS, WEAPONS_AT,
    };
    use crate::items;
    use crate::update::{
        format_http_error, is_clean_commit_sha, is_trusted_github_url, parse_commit_sha_json,
        parse_release_json, parse_sha256_hex, verify_sha256, HttpResponse,
    };
    use crate::waypoints;

    struct MemInventory {
        buf: Vec<u8>,
        puts: usize,
    }

    impl MemInventory {
        fn new() -> Self {
            let mut buf = vec![0xFFu8; BLOCK_SIZE];
            buf[CHIP_CAPACITY_AT..CHIP_CAPACITY_AT + 4].copy_from_slice(&0u32.to_le_bytes());
            Self { buf, puts: 0 }
        }
    }

    impl InventoryView for MemInventory {
        fn i32_at(&self, at: usize) -> i32 {
            if at + 4 <= self.buf.len() {
                i32::from_le_bytes(self.buf[at..at + 4].try_into().unwrap())
            } else {
                -1
            }
        }

        fn put(&mut self, at: usize, data: &[u8]) {
            if at + data.len() <= self.buf.len() {
                self.buf[at..at + data.len()].copy_from_slice(data);
                self.puts += 1;
            }
        }
    }

    fn bytes_to_hex(b: &[u8; 32]) -> String {
        b.iter().map(|v| format!("{v:02x}")).collect()
    }

    #[test]
    fn test_update_core() {
        // Allowed GitHub HTTPS:443 URLs
        let (h, _) = is_trusted_github_url("https://api.github.com/repos/a/b/releases/latest")
            .expect("api.github.com");
        assert_eq!(h, "api.github.com");
        assert!(is_trusted_github_url(
            "https://github.com/a/b/releases/download/v1.0/NierTrainer.exe"
        )
        .is_some());
        let (_, path) =
            is_trusted_github_url("https://objects.githubusercontent.com/pkg?sig=1#frag")
                .expect("objects");
        assert_eq!(path, "/pkg?sig=1");
        assert!(is_trusted_github_url("https://release-assets.githubusercontent.com/file").is_some());

        // Rejected URLs: HTTP, wrong port, userinfo, trailing dot, non-GitHub host
        assert!(is_trusted_github_url("http://github.com/a/b").is_none());
        assert!(is_trusted_github_url("https://github.com:8443/a/b").is_none());
        assert!(is_trusted_github_url("https://user:pass@github.com/a/b").is_none());
        assert!(is_trusted_github_url("https://api.github.com./repos/a/b").is_none());
        assert!(is_trusted_github_url("https://evil.example.com/NierTrainer.exe").is_none());
        assert!(is_trusted_github_url("https://github.com.evil.com/a/b").is_none());

        // Release JSON with nested "uploader" object AND sibling asset carrying a decoy digest
        let valid_hash = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let decoy_hash = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";
        let release_json = format!(
            r#"{{
                "tag_name": "v1.2.3",
                "body": "fake \"digest\": \"sha256:{decoy_hash}\"",
                "assets": [
                    {{
                        "name": "NierTrainer.exe",
                        "digest": "sha256:{valid_hash}",
                        "uploader": {{ "login": "bot", "id": 1234 }},
                        "browser_download_url": "https://github.com/owner/repo/releases/download/v1.2.3/NierTrainer.exe"
                    }},
                    {{
                        "name": "other.bin",
                        "digest": "sha256:{decoy_hash}",
                        "browser_download_url": "https://github.com/owner/repo/releases/download/v1.2.3/other.bin"
                    }}
                ]
            }}"#
        );
        let info = parse_release_json(&release_json, "owner/repo", "NierTrainer.exe").unwrap();
        assert_eq!(info.tag, "v1.2.3");
        assert_eq!(bytes_to_hex(&info.sha256), valid_hash);

        // Missing digest on target asset MUST fail even if a later asset has a digest
        let missing_digest_json = format!(
            r#"{{
                "tag_name": "v1.2.3",
                "assets": [
                    {{
                        "name": "NierTrainer.exe",
                        "uploader": {{ "login": "bot" }},
                        "browser_download_url": "https://github.com/owner/repo/releases/download/v1.2.3/NierTrainer.exe"
                    }},
                    {{
                        "name": "other.bin",
                        "digest": "sha256:{decoy_hash}",
                        "browser_download_url": "https://github.com/owner/repo/releases/download/v1.2.3/other.bin"
                    }}
                ]
            }}"#
        );
        let err = parse_release_json(&missing_digest_json, "owner/repo", "NierTrainer.exe")
            .unwrap_err();
        assert_eq!(err, "release has no exe hash");

        // Commit SHA parsing
        let commit_json = r#"{"sha":"0123456789abcdef0123456789abcdef01234567","parents":[{"sha":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]}"#;
        assert_eq!(
            parse_commit_sha_json(commit_json).as_deref(),
            Some("0123456789abcdef0123456789abcdef01234567")
        );
        assert!(!is_clean_commit_sha(
            "0123456789abcdef0123456789abcdef01234567-dirty"
        ));

        // SHA-256 verification
        let mut expected =
            parse_sha256_hex("sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
                .unwrap();
        assert!(verify_sha256(b"abc", &expected));
        expected[0] ^= 0xFF;
        assert!(!verify_sha256(b"abc", &expected));

        // HTTP 403 / 429 rate-limit formatting
        let r403 = HttpResponse {
            status: 403,
            rate_limit_remaining: 0,
            rate_limit_reset_unix: 1700000000,
            ..Default::default()
        };
        assert!(format_http_error(&r403).contains("rate limit"));

        let r429 = HttpResponse {
            status: 429,
            retry_after_sec: 42,
            ..Default::default()
        };
        assert!(format_http_error(&r429).contains("42 s"));
    }

    #[test]
    fn test_inventory_layout_and_ops() {
        assert_eq!(WEAPONS_AT, 0x1800);
        assert_eq!(PODS_AT, 0x1E40);
        assert_eq!(CHIP_CAPACITY_AT, 0x1F48);
        assert_eq!(CHIPS_AT, 0x1F4C);
        assert_eq!(BLOCK_SIZE, 0x578C);
        assert_eq!(SAFE_WEAPON_SLOTS, 79);

        let mut inv = MemInventory::new();

        // GiveItem guards count <= 0 and avoids redundant writes
        assert!(!inv.give_item(0, 0));
        assert!(!inv.give_item(0, -5));
        assert!(inv.give_item(0, 50));
        inv.puts = 0;
        assert!(inv.give_item(0, 20)); // already 50 >= 20 -> no put
        assert_eq!(inv.puts, 0);
        assert!(inv.give_item(0, 99)); // raises to 99 -> 1 put
        assert_eq!(inv.puts, 1);

        // UnlockWeapon MUST stop at slot 78 (never touch slot 79!)
        for i in 0..79 {
            assert!(inv.unlock_weapon(1000 + i, 4));
        }
        assert!(!inv.unlock_weapon(1099, 1));
        assert_eq!(inv.weapon_id(79), -1);
        assert!(inv.has_weapon(1000));
        assert!(inv.has_weapon(1078));
        assert!(!inv.has_weapon(1099));

        // Clamp SetWeaponLevel 1..4
        inv.set_weapon_level(0, 99);
        assert_eq!(inv.weapon_level(0), 4);
        inv.set_weapon_level(0, -3);
        assert_eq!(inv.weapon_level(0), 1);

        // Chip capacity 40 -> 128 via |= 0xEF
        assert_eq!(inv.chip_capacity(), 40);
        assert!(inv.unlock_max_chip_capacity());
        assert_eq!(inv.chip_capacity_bits(), 0xEF);
        assert_eq!(inv.chip_capacity(), 128);

        // Chip give, read, weight edit, level edit, delete, and equipped-chip guard
        let atk = &chips::TYPES[0];
        assert!(inv.give_chip(atk, 3, Some(6)));
        let ci = inv.read_chip(0).unwrap();
        assert_eq!(ci.type_id, atk.type_id);
        assert_eq!(ci.level, 3);
        assert_eq!(ci.weight, 6);
        assert!(!ci.equipped());

        assert!(inv.set_chip_weight(0, 99));
        assert_eq!(inv.read_chip(0).unwrap().weight, CHIP_MAX_WEIGHT);
        assert!(inv.set_chip_level(0, atk, 8));
        let ci2 = inv.read_chip(0).unwrap();
        assert_eq!(ci2.level, 8);
        assert_eq!(ci2.code, atk.base_code + 8);

        // Mark chip as equipped in Set A: delete_chip(false) refuses; delete_chip(true) clears
        inv.put(CHIPS_AT + 20, &0i32.to_le_bytes());
        assert!(inv.read_chip(0).unwrap().equipped());
        assert!(!inv.delete_chip(0, false));
        assert!(inv.chip_used(0));
        assert!(inv.delete_chip(0, true));
        assert!(!inv.chip_used(0));

        // GivePod / HasPod bounds check
        assert!(!inv.has_pod(999));
        inv.give_pod(0);
        assert!(inv.has_pod(0));
    }

    #[test]
    fn test_catalog_zero_orphans() {
        let total: usize = ItemCategory::ALL
            .iter()
            .map(|&c| catalog::category_item_count(c))
            .sum();
        assert_eq!(total, items::ITEMS.len());
        assert_eq!(total, 262);

        for &id in catalog::MATERIAL_IDS {
            assert_ne!(id, 590);
            assert!(items::find(items::ITEMS, id).is_some());
        }
        for &id in catalog::CONSUMABLE_IDS {
            assert!(items::find(items::ITEMS, id).is_some());
        }

        assert_eq!(
            items::find(items::ITEMS, 8036),
            Some("Freshwater Ray Machine")
        );
        assert_eq!(
            items::find(items::ITEMS, 850),
            Some("Book: \"Reflections\"")
        );
        assert_eq!(chips::TYPES[8].name, "Max HP Up");
        assert_eq!(chips::TYPES[15].name, "EXP Gain Up");
        assert_eq!(chips::TYPES[18].name, "Damage Absorb");
        assert_eq!(chips::TYPES[33].name, "HUD HP Gauge");
        assert_eq!(chips::TYPES[41].name, "HUD Skill Gauge");
        assert_eq!(chips::TYPES[44].name, "HUD EXP Gauge");

        // UTF-8 Cyrillic fold check
        assert_eq!(catalog::fold_utf8("Крыша"), "крыша");
        assert!(catalog::contains_folded("Лагерь", "лаг"));
    }

    #[test]
    fn test_waypoints_round_trip() {
        let tmp = std::env::temp_dir().join("nier_trainer_waypoints_rs_test.json");
        let _ = fs::remove_file(&tmp);

        {
            let mut store = waypoints::Store::with_path(tmp.clone());
            assert!(store.load().is_ok());
            assert!(store.add("Лагерь \"A\"", 259.125, 9.5, 665.25).is_ok());
            assert!(store.add("Engels Skip", -464.5, 12.75, 548.0).is_ok());
            assert!(store.add("   ", 0.0, 0.0, 0.0).is_err());
            assert!(store.rename(1, "Завод").is_ok());
        }
        {
            let mut loaded = waypoints::Store::with_path(tmp.clone());
            assert!(loaded.load().is_ok());
            assert_eq!(loaded.len(), 2);
            assert_eq!(loaded.list()[0].name, "Лагерь \"A\"");
            assert!((loaded.list()[0].x - 259.125).abs() < 1e-4);
            assert_eq!(loaded.list()[1].name, "Завод");
            assert!(loaded.remove(0).is_ok());
            assert_eq!(loaded.len(), 1);
        }
        {
            let mut reloaded = waypoints::Store::with_path(tmp.clone());
            assert!(reloaded.load().is_ok());
            assert_eq!(reloaded.len(), 1);
            assert_eq!(reloaded.list()[0].name, "Завод");
        }
        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn test_signatures_patches_and_caves() {
        let patches = default_patches();
        assert_eq!(patches.len(), PATCH_COUNT);
        assert_eq!(patches.len(), 14);
        let total_parts: usize = patches.iter().map(|p| p.parts.len()).sum();
        assert_eq!(total_parts, 20);

        // Verify every patch part's orig bytes match its sig at +skip and patched length == orig length
        for p in &patches {
            for part in &p.parts {
                let sig_pat = pattern(part.sig);
                assert!(!sig_pat.is_empty(), "empty sig in {}", p.name);
                assert_eq!(
                    part.orig.len(),
                    part.patched.len(),
                    "orig/patched length mismatch in {}",
                    p.name
                );
                assert!(
                    part.skip + part.orig.len() <= sig_pat.len(),
                    "skip out of bounds in {}",
                    p.name
                );
                for (i, &ob) in part.orig.iter().enumerate() {
                    assert_eq!(
                        sig_pat[part.skip + i],
                        ob,
                        "sig byte mismatch at {}+{} in {}",
                        part.skip,
                        i,
                        p.name
                    );
                }
            }
        }
        assert_eq!(patches[PatchId::Godmode as usize].parts.len(), 3);
        assert!(patches[PatchId::Godmode as usize].parts[1].optional);
        assert!(patches[PatchId::Godmode as usize].parts[2].optional);
        assert_eq!(patches[PatchId::FreeFly as usize].parts[0].patched, vec![0x90, 0x90, 0x90, 0x90]);

        // Verify all non-patch signatures parse cleanly and scanner finds synthetic matches
        let all_sigs = [
            FUNDS_CODE_SIG,
            PLAYER_GETTER_SIG,
            PLAYER_RESOLVER_SIG,
            CAMERA_PAIR_SIG,
            SET_LEVEL_SIG,
            ROBOTS_AOB,
            ROBOTS_LEFT_AOB,
            ANIMALS_AOB,
            ANIMALS_LEFT_AOB,
            HOOK_SIG,
            HOOK_LEFT_SIG,
            DIE_SIG,
            KILL_FN_SIG,
            TRIAL_RESOLVER_SIG,
            PUMP_SIG,
            PUMP_LEFT_SIG,
            CLASS_CAST_SIG,
            TIME_UPDATE_SIG,
            TIME_UPDATE_LEFT_SIG,
            TIME_GET_DT_SIG,
            POD_LEVELS_CHECK_SIG,
            CHIP_CAP_BITMASK_REF_SIG,
        ];
        for s in all_sigs {
            let pat = pattern(s);
            assert!(pat.len() >= 10, "signature too short: {s}");
            let synth: Vec<u8> = pat.iter().map(|b| b.unwrap_or(0x42)).collect();
            let snap = ModuleSnapshot {
                regions: vec![ExecRegion {
                    base: 0x14000_0000,
                    data: synth,
                }],
            };
            assert_eq!(snap.scan_unique(s), 0x14000_0000);
        }

        // Verify code cave byte sizes match the verified C++ audit report:
        //   Damage (Robots):  77 bytes (budget 112 B)
        //   Damage (Animals): 76 bytes (budget 3968 B)
        //   Trial (Arena):    381 bytes (budget 4080 B)
        //   Trial (Pump):     491 bytes (budget 4080 B)
        //   TimeMgr::update:  21 bytes (budget 4080 B)
        let mem = 0x14100_0000usize;

        let mut a_rob = Asm::new(mem + ROBOTS_CODE);
        emit_damage_cave(&mut a_rob, mem, true, KILL_DAMAGE_ROBOTS, ROBOTS_ORIG, 0x14066_D57E);
        assert!(a_rob.finish());
        assert_eq!(a_rob.b.len(), 77);

        let mut a_ani = Asm::new(mem + ANIMALS_CODE);
        emit_damage_cave(&mut a_ani, mem, false, KILL_DAMAGE_ANIMALS, ANIMALS_ORIG, 0x1404F_E043);
        assert!(a_ani.finish());
        assert_eq!(a_ani.b.len(), 76);

        let mut a_arena = Asm::new(mem + 0x10);
        let tail = a_arena.label();
        a_arena.bytes(&[0x83, 0x79, 0x48, 0x06, 0x0F, 0x85]);
        a_arena.rel(tail);
        a_arena.bytes(&[0x83, 0x79, 0x50, 0x00, 0x0F, 0x85]);
        a_arena.rel(tail);
        a_arena.bytes(&[0xF0, 0x0F, 0xBA, 0x35]);
        a_arena.rel_abs(mem, 1);
        a_arena.bytes(&[0x00]);
        a_arena.bytes(&[0x0F, 0x83]);
        a_arena.rel(tail);
        a_arena.bytes(&[0x48, 0x89, 0xCF]);
        emit_kill_pass(&mut a_arena, 0x14102_9850, 0x14102_9860, 0x14074_5F20, 0x14030_8550, 0x14049_EB50, |a| a.bytes(&[0x3B, 0x47, 0x70]), 0);
        a_arena.bind(tail);
        a_arena.bytes(HOOK_ORIG);
        a_arena.bytes(&[0xE9]);
        a_arena.rel_abs(0x14039_E73B, 0);
        assert!(a_arena.finish());
        assert_eq!(a_arena.b.len(), 381);

        let mut a_pump = Asm::new(mem + 0x10);
        let tail2 = a_pump.label();
        a_pump.bytes(&[0x48, 0xB8]);
        a_pump.imm64(0x14125_05DC);
        a_pump.bytes(&[0x83, 0x38, 0x00, 0x0F, 0x84]);
        a_pump.rel(tail2);
        a_pump.bytes(&[0xF0, 0x0F, 0xBA, 0x35]);
        a_pump.rel_abs(mem, 1);
        a_pump.bytes(&[0x00]);
        a_pump.bytes(&[0x0F, 0x83]);
        a_pump.rel(tail2);
        emit_kill_pass(
            &mut a_pump,
            0x14102_9850,
            0x14102_9860,
            0x14074_5F20,
            0x14030_8550,
            0x14049_EB50,
            |a| {
                a.bytes(&[0x48, 0xBA]);
                a.imm64(0x14125_05DC);
                a.bytes(&[0x3B, 0x02]);
            },
            0x1408A_4790,
        );
        a_pump.bind(tail2);
        a_pump.bytes(PUMP_ORIG);
        a_pump.bytes(&[0xE9]);
        a_pump.rel_abs(0x14026_E365, 0);
        assert!(a_pump.finish());
        assert_eq!(a_pump.b.len(), 491);

        let mut a_time = Asm::new(mem + 0x10);
        emit_time_scale_cave(&mut a_time, mem, 0x14014_BFF0);
        assert!(a_time.finish());
        assert_eq!(a_time.b.len(), 21);
        assert_eq!(&a_time.b[..8], TIME_UPDATE_ORIG);
    }

    #[test]
    fn test_webview2_trusted_hosts() {
        assert!(crate::webview2::is_trusted_microsoft_host("go.microsoft.com"));
        assert!(crate::webview2::is_trusted_microsoft_host(
            "msedge.sf.dl.delivery.mp.microsoft.com"
        ));
        assert!(crate::webview2::is_trusted_microsoft_host("MICROSOFT.COM"));
        assert!(!crate::webview2::is_trusted_microsoft_host("evil.com"));
        assert!(!crate::webview2::is_trusted_microsoft_host("microsoft.com.evil.com"));
        assert!(!crate::webview2::is_trusted_microsoft_host("notmicrosoft.com"));
    }
}
