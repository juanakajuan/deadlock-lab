use std::collections::HashMap;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    Assets,
    api::{self, Fetched, Validator},
    local::Local,
    model::ItemKind,
};

const CACHE: &str = "shop-v1.json";

#[derive(Clone, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    pub kind: ItemKind,
    #[serde(default)]
    pub tier: u8,
    pub cost: u32,
    pub components: Vec<u32>,
    pub effects: Vec<Effect>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Effect {
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub featured_count: usize,
    pub stats: Vec<String>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Catalog {
    pub items: HashMap<u32, Item>,
    #[serde(default)]
    pub validator: Option<Validator>,
}

impl Catalog {
    pub fn load(local: &Local) -> Self {
        if let Ok(Some(shop)) = local.load::<Self>(CACHE)
            && !shop.items.is_empty()
        {
            return shop;
        }
        Assets::get("shop.json")
            .and_then(|asset| serde_json::from_slice(&asset.data).ok())
            .and_then(|assets| Self::from_assets(assets).ok())
            .unwrap_or_default()
    }

    pub fn refresh(local: &Local, known: Option<&Validator>) -> Result<Option<Self>> {
        let fetched = api::get_if_changed("assets/items/by-type/upgrade", known)?;
        let Fetched::Changed { body, validator } = fetched else {
            return Ok(None);
        };
        let shop = Self {
            validator,
            ..Self::from_assets(body)?
        };
        if let Err(error) = local.save(CACHE, &shop) {
            eprintln!("Could not cache item stats: {error}");
        }
        Ok(Some(shop))
    }

    fn from_assets(assets: Vec<Asset>) -> Result<Self> {
        let upgrades: Vec<_> = assets
            .into_iter()
            .filter_map(|asset| match asset {
                Asset::Upgrade(raw)
                    if raw.shopable
                        && !raw.disabled
                        && (1..=4).contains(&raw.item_tier)
                        && !raw.name.starts_with("upgrade_") =>
                {
                    Some(raw)
                }
                _ => None,
            })
            .collect();
        let ids: HashMap<_, _> = upgrades
            .iter()
            .map(|u| (u.class_name.as_str(), u.id))
            .collect();
        let mut items = HashMap::new();
        for raw in &upgrades {
            let item = Item {
                name: raw.name.clone(),
                kind: raw.item_slot_type,
                tier: raw.item_tier,
                cost: raw.cost,
                components: raw
                    .component_items
                    .iter()
                    .filter_map(|key| ids.get(key.as_str()).copied())
                    .collect(),
                effects: raw.effects(),
            };
            ensure!(
                raw.id != 0 && item.cost > 0 && !item.name.is_empty() && !item.effects.is_empty(),
                "Invalid shop item: {}",
                raw.name
            );
            ensure!(items.insert(raw.id, item).is_none(), "Duplicate shop ID");
        }
        ensure!(!items.is_empty(), "Empty item catalog");
        Ok(Self {
            items,
            validator: None,
        })
    }

    pub fn core_cost(&self, ids: impl Iterator<Item = u32>) -> Option<u64> {
        let mut owned = Vec::new();
        let mut cost = 0_u64;
        for id in ids {
            let item = self.items.get(&id)?;
            let mut components = item.components.clone();
            let mut credit = 0;
            let mut seen = std::collections::HashSet::new();
            while let Some(component) = components.pop() {
                if !seen.insert(component) {
                    continue;
                }
                let part = self.items.get(&component)?;
                if let Some(i) = owned.iter().position(|&id| id == component) {
                    owned.swap_remove(i);
                    credit += u64::from(part.cost);
                } else {
                    components.extend(&part.components);
                }
            }
            cost += u64::from(item.cost).saturating_sub(credit);
            owned.push(id);
        }
        Some(cost)
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Asset {
    Upgrade(Box<RawItem>),
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct RawItem {
    id: u32,
    name: String,
    class_name: String,
    cost: u32,
    item_slot_type: ItemKind,
    item_tier: u8,
    shopable: bool,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    component_items: Vec<String>,
    properties: HashMap<String, Property>,
    tooltip_sections: Vec<Section>,
    description: Description,
}

#[derive(Deserialize)]
struct Description {
    desc: Option<String>,
}

#[derive(Deserialize)]
struct Section {
    section_type: Option<String>,
    #[serde(default)]
    section_attributes: Vec<Attributes>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Attributes {
    loc_string: String,
    properties: Vec<String>,
    elevated_properties: Vec<String>,
    important_properties: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Property {
    value: Value,
    label: String,
    prefix: String,
    postfix: String,
}

impl Property {
    fn stat(&self) -> Option<String> {
        let value = match &self.value {
            Value::Number(n) => n.as_f64()?.to_string(),
            Value::String(s) if !s.is_empty() => s.clone(),
            _ => return None,
        };
        let value = value.trim();
        let magnitude = value.trim_end_matches(['m', 's', '%']).trim();
        if self.label.is_empty() || magnitude.parse::<f64>() == Ok(0.) {
            return None;
        }
        let prefix = match self.prefix.as_str() {
            _ if value.starts_with(['-', '+']) => "",
            "{s:sign}" => "+",
            sign => sign,
        };
        let (number, unit) = match self.postfix.trim() {
            "m" if self.label.ends_with("Speed") => (magnitude, " m/s"),
            "m/s" if value.ends_with('m') => (magnitude, " m/s"),
            unit if value.ends_with(unit) => (value, ""),
            _ => (value, self.postfix.as_str()),
        };
        Some(format!("{prefix}{number}{unit} {}", self.label))
    }
}

impl RawItem {
    fn effects(&self) -> Vec<Effect> {
        let mut effects = Vec::new();
        let mut has_cooldown = false;
        for section in &self.tooltip_sections {
            let title = match section.section_type.as_deref() {
                Some("active") => "Active",
                Some("innate") => "Stats",
                _ => "Passive",
            };
            for attr in &section.section_attributes {
                let mut stats = Vec::new();
                let mut featured_count = 0;
                for key in attr
                    .elevated_properties
                    .iter()
                    .chain(&attr.important_properties)
                    .chain(&attr.properties)
                {
                    if let Some(stat) = self.properties.get(key).and_then(Property::stat)
                        && !stats.contains(&stat)
                    {
                        has_cooldown |= key == "AbilityCooldown";
                        if attr.important_properties.contains(key)
                            || attr.elevated_properties.contains(key)
                        {
                            featured_count += 1;
                        }
                        stats.push(stat);
                    }
                }
                let description = plain(&attr.loc_string);
                if !description.is_empty() || !stats.is_empty() {
                    effects.push(Effect {
                        title: title.into(),
                        description,
                        featured_count,
                        stats,
                    });
                }
            }
        }
        if effects.iter().all(|e| e.description.is_empty())
            && let Some(desc) = &self.description.desc
            && !desc.is_empty()
        {
            effects.push(Effect {
                title: "Effect".into(),
                description: plain(desc),
                featured_count: 0,
                stats: Vec::new(),
            });
        }
        if !has_cooldown
            && let Some(prop) = self.properties.get("AbilityCooldown")
            && let Some(stat) = prop.stat()
            && let Some(effect) = effects.iter_mut().find(|e| e.title != "Stats")
        {
            effect.stats.push(stat);
        }
        effects
    }
}

fn plain(markup: &str) -> String {
    let mut output = String::new();
    let mut rest = markup;
    while let Some((before, tag)) = rest.split_once('<') {
        let Some((tag, after)) = tag.split_once('>') else {
            break;
        };
        output.push_str(before);
        if tag.starts_with("br") {
            output.push(' ');
        }
        rest = after;
    }
    output.push_str(rest);
    output.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shop_filters_nonstandard_items_and_formats_live_tooltip_fields() {
        assert_eq!(plain("Take <3 damage"), "Take <3 damage");
        let mut item = json!({
            "type":"upgrade", "id":8, "name":"Test", "class_name":"item", "shopable":true,
            "cost":800, "item_slot_type":"spirit", "item_tier":1, "description":{},
            "properties":{
                "Range":{"value":"30m", "postfix":"m","label":"Range"},
                "Move":{"value":"4m","postfix":" m/s","label":"Move Speed"},
                "Fire":{"value":"0","prefix":"{s:sign}","postfix":"%","label":"Fire Rate"},
                "AbilityCooldown":{"value":6.25, "postfix":"s","label":"Cooldown"},
                "Slow":{"value":"32", "prefix":"-", "postfix":"%","label":"Speed"},
                "Power":{"value":"10","prefix":"{s:sign}","label":"Power"}
            },
            "tooltip_sections":[{"section_type":"active","section_attributes":[{
                "loc_string":"Apply <span>slow</span><br><svg><path d='x'/></svg>on hit.",
                "important_properties":["Slow"],"properties":["Range","Fire","Move"],"elevated_properties":["Power"]
            }]}]
        });
        let mut rows = vec![item.clone(), json!({"type":"ability"})];
        for (field, value) in [
            ("disabled", json!(true)),
            ("shopable", json!(false)),
            ("item_tier", json!(5)),
        ] {
            let mut excluded = item.clone();
            excluded[field] = value;
            rows.push(excluded);
        }
        item["id"] = json!(9);
        item["class_name"] = json!("upgrade");
        item["component_items"] = json!(["item"]);
        item["cost"] = json!(1600);
        item["item_tier"] = json!(2);
        rows.push(item);
        let catalog = Catalog::from_assets(serde_json::from_value(json!(rows)).unwrap()).unwrap();
        assert_eq!(catalog.items.len(), 2);
        assert_eq!(catalog.items[&8].tier, 1);
        assert_eq!(catalog.items[&9].tier, 2);
        let effect = &catalog.items[&8].effects[0];
        assert_eq!(effect.description, "Apply slow on hit.");
        assert_eq!(effect.featured_count, 2);
        assert_eq!(
            effect.stats,
            [
                "+10 Power",
                "-32% Speed",
                "30m Range",
                "4 m/s Move Speed",
                "6.25s Cooldown"
            ]
        );
        assert_eq!(catalog.core_cost([8, 9].into_iter()), Some(1600));
        assert_eq!(catalog.core_cost([9, 8].into_iter()), Some(2400));
        assert_eq!(catalog.core_cost([42].into_iter()), None);
        assert!(Catalog::from_assets(vec![]).is_err());
    }

    #[test]
    #[ignore = "requires the live Deadlock item catalog"]
    fn live_shop_has_all_three_item_kinds() -> Result<()> {
        let shop = Catalog::from_assets(api::get("assets/items/by-type/upgrade")?)?;
        for kind in [ItemKind::Spirit, ItemKind::Vitality, ItemKind::Weapon] {
            assert!(shop.items.values().any(|i| i.kind == kind));
        }
        Ok(())
    }
}
