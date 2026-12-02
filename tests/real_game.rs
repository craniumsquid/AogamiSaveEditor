//! Checks against the game's own files. They are the game's and not in the repository:
//! point `AOGAMI_GAME` at the game's folder (SMT5V) to run these. Without it the tests pass
//! without checking anything.

use aogami::gamedata::GameData;

#[test]
fn reads_names_and_limits_from_the_game() {
    let Some(dir) = std::env::var_os("AOGAMI_GAME") else {
        eprintln!("AOGAMI_GAME isn't set: skipping the checks against the game's files");
        return;
    };
    let data = GameData::load(std::path::Path::new(&dir)).unwrap();
    assert_eq!(data.item_count(), 896);
    assert_eq!(data.item_name(0), None);
    assert_eq!(data.item_name(1), Some("Life Stone"));
    assert_eq!(data.item_name(55), Some("Spyglass"));
    assert_eq!(data.item_limit(1), Some(50));
    assert_eq!(data.item_limit(2), Some(30));
    assert_eq!(data.demon_name(144), Some("Bugs"));
    assert_eq!(data.demon_name(258), Some("Archangel"));
    // Slime's skills in slot 7, as the game's menu shows them.
    assert_eq!(data.skill_name(157), Some("Lunge"));
    assert_eq!(data.skill_name(95), Some("Dustoma"));
    assert_eq!(data.skill_name(1), Some("Agi"));
    use aogami::gamedata::SkillOwner;
    assert_eq!(data.skill_owner(1), Some(SkillOwner::Anyone));
    assert_eq!(data.skill_owner(450), Some(SkillOwner::Nahobino)); // Rooted Soul
    assert_eq!(data.skill_owner(436), Some(SkillOwner::Demon(38))); // Amanozako's
    assert_eq!(data.skill_owner(477), Some(SkillOwner::Demons)); // Inspiring Leader
    assert_eq!(data.skill_owner(156), Some(SkillOwner::Enemies)); // Escape
                                                                  // Miracles: 135 used, with Divine Garrison II needing I.
    assert_eq!(data.miracles().len(), 135);
    let garrison = data.miracle(56).unwrap();
    assert_eq!(garrison.name, "Divine Garrison II");
    assert_eq!(garrison.prerequisite, Some(55));
    assert_eq!(garrison.cost, 20);
    assert_eq!(garrison.description, "Increases demon stock by 1.");
    // The demons the Compendium can hold: every one the game uses but Tao and Yoko, who join
    // the party. Both forms of Abdiel and of Nuwa are in it.
    let demons = data.compendium_demons();
    assert_eq!(demons.len(), 275);
    assert!(data.demon_base(365).is_none() && data.demon_base(366).is_none());
    assert!(data.demon_base(240).is_some() && data.demon_base(264).is_some());
    // Pixie at level 2, as a real save has it; Girimekhala, a Vile, by normal fusion.
    let pixie = data.demon_base(59).unwrap();
    assert_eq!((pixie.level, pixie.stats), (2, [32, 82, 2, 4, 7, 8, 6]));
    let girimekhala = data.demon_base(232).unwrap();
    assert_eq!(data.race_name(girimekhala.race), Some("Vile"));
    assert!(!girimekhala.special && data.demon_base(1).unwrap().special);
}
