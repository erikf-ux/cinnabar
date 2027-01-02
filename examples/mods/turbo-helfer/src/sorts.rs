//! What an item is, whatever its material or colour, so a preset can take another of its sort.

/// An item's sort and how it compares with others of that sort.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sort {
    /// `sword`, `wool`, `planks`: the name without material, colour or wood.
    pub name: String,
    /// Better material is higher; `None` where the sort knows no better and worse.
    pub tier: Option<u8>,
}

/// Longer names stand before the ones they contain.
const COLORS: [&str; 17] = [
    "light_blue",
    "light_gray",
    "silver",
    "white",
    "orange",
    "magenta",
    "yellow",
    "lime",
    "pink",
    "gray",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
];
/// Only sorts that come in every colour lose it: a red mushroom stays one.
const COLORED: [&str; 19] = [
    "wool",
    "wool_slab",
    "wool_stairs",
    "concrete_slab",
    "concrete_stairs",
    "carpet",
    "concrete",
    "concrete_powder",
    "terracotta",
    "glazed_terracotta",
    "stained_glass",
    "stained_glass_pane",
    "candle",
    "shulker_box",
    "bed",
    "banner",
    "dye",
    "bundle",
    "harness",
];
const WOODS: [&str; 12] = [
    "dark_oak", "pale_oak", "oak", "spruce", "birch", "jungle", "acacia", "mangrove", "cherry",
    "bamboo", "crimson", "warped",
];
const WOODEN: [&str; 16] = [
    "planks",
    "log",
    "wood",
    "stem",
    "hyphae",
    "slab",
    "stairs",
    "fence",
    "fence_gate",
    "door",
    "trapdoor",
    "button",
    "pressure_plate",
    "sign",
    "boat",
    "leaves",
];
const GEAR: [&str; 10] = [
    "sword",
    "pickaxe",
    "axe",
    "shovel",
    "hoe",
    "spear",
    "helmet",
    "chestplate",
    "leggings",
    "boots",
];
/// Worst first.
const MATERIALS: [&str; 10] = [
    "wooden",
    "leather",
    "golden",
    "stone",
    "copper",
    "chainmail",
    "turtle",
    "iron",
    "diamond",
    "netherite",
];

/// The sort of the item called `identifier`; an item without variants is a sort of its own.
pub fn sort(identifier: &str) -> Sort {
    let plain = |name: &str| Sort {
        name: name.to_owned(),
        tier: None,
    };
    let Some(name) = identifier.strip_prefix("minecraft:") else {
        return plain(identifier);
    };
    if let Some((material, sort)) = name.rsplit_once('_')
        && GEAR.contains(&sort)
        && let Some(tier) = MATERIALS.iter().position(|known| *known == material)
    {
        return Sort {
            name: sort.to_owned(),
            tier: Some(tier as u8),
        };
    }
    let without = |variants: &[&str], sorts: &[&str]| {
        variants.iter().find_map(|variant| {
            let rest = name.strip_prefix(variant)?.strip_prefix('_')?;
            sorts.contains(&rest).then_some(rest)
        })
    };
    let name = without(&COLORS, &COLORED)
        .or_else(|| without(&WOODS, &WOODEN))
        .unwrap_or(name);
    plain(match name {
        "hardened_clay" | "stained_hardened_clay" | "glazed_terracotta" => "terracotta",
        "stained_glass" | "hard_glass" | "hard_stained_glass" => "glass",
        "stained_glass_pane" => "glass_pane",
        "undyed_shulker_box" => "shulker_box",
        "stem" => "log",
        "hyphae" => "wood",
        name => name,
    })
}

/// What a sort is good for. A slot whose sort is missing altogether takes another of its use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Building,
    Food,
    Bow,
}

pub fn usage(sort: &str) -> Option<Use> {
    const BUILDING: [&str; 22] = [
        "wool",
        "concrete",
        "terracotta",
        "planks",
        "log",
        "wood",
        "end_stone",
        "end_bricks",
        "stone",
        "cobblestone",
        "deepslate",
        "cobbled_deepslate",
        "sandstone",
        "red_sandstone",
        "dirt",
        "netherrack",
        "stonebrick",
        "stone_bricks",
        "brick_block",
        "obsidian",
        "glass",
        "clay",
    ];
    const FOOD: [&str; 14] = [
        "bread",
        "apple",
        "cooked_beef",
        "cooked_porkchop",
        "cooked_chicken",
        "cooked_mutton",
        "cooked_rabbit",
        "cooked_cod",
        "cooked_salmon",
        "baked_potato",
        "golden_carrot",
        "carrot",
        "cookie",
        "melon_slice",
    ];
    if BUILDING.contains(&sort) {
        Some(Use::Building)
    } else if FOOD.contains(&sort) {
        Some(Use::Food)
    } else {
        matches!(sort, "bow" | "crossbow").then_some(Use::Bow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(item: &str) -> String {
        sort(&format!("minecraft:{item}")).name
    }

    #[test]
    fn colours_and_woods_are_one_sort_and_materials_have_an_order() {
        assert_eq!(name("light_blue_wool"), "wool");
        assert_eq!(name("red_wool"), "wool");
        assert_eq!(name("wool"), "wool");
        assert_eq!(name("silver_glazed_terracotta"), name("hardened_clay"));
        assert_eq!(name("lime_stained_glass"), "glass");
        assert_eq!(name("dark_oak_planks"), name("birch_planks"));
        assert_eq!(name("crimson_stem"), "log");
        assert_ne!(name("white_concrete"), name("white_concrete_powder"));
        for own in [
            "red_mushroom",
            "blue_ice",
            "golden_apple",
            "stone",
            "redstone",
        ] {
            assert_eq!(name(own), own);
        }
        let tier = |item: &str| sort(&format!("minecraft:{item}")).tier;
        assert!(tier("netherite_sword") > tier("diamond_sword"));
        assert!(tier("iron_axe") > tier("stone_axe"));
        assert_eq!(name("iron_pickaxe"), "pickaxe");
        assert_eq!(tier("diamond_block"), None);
        assert_eq!(sort("server:red_wool").name, "server:red_wool");
    }
}
