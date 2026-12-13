use std::collections::BTreeMap;

use super::{Line, MatchInfo, team};
use crate::model::{MatchEvent, Moment, Team};
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::Value;

pub(super) fn number<'de, D: Deserializer<'de>>(de: D) -> Result<Option<u32>, D::Error> {
    Ok(Value::deserialize(de)?
        .as_u64()
        .and_then(|n| n.try_into().ok()))
}

pub(super) fn rows<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    de: D,
) -> Result<Vec<T>, D::Error> {
    let Value::Array(rows) = Value::deserialize(de)? else {
        return Ok(Vec::new());
    };
    Ok(rows
        .into_iter()
        .filter_map(|row| serde_json::from_value(row).ok())
        .collect())
}

#[derive(Deserialize)]
pub(super) struct Item {
    item_id: u32,
    game_time_s: u32,
}

#[derive(Deserialize)]
pub(super) struct MidBoss {
    destroyed_time_s: u32,
    #[serde(deserialize_with = "team")]
    team_killed: Team,
}

#[derive(Deserialize)]
pub(super) struct Objective {
    destroyed_time_s: u32,
    #[serde(deserialize_with = "team")]
    team: Team,
    team_objective_id: u32,
}

impl Objective {
    fn name(&self) -> String {
        match self.team_objective_id {
            0 => "Patron core".into(),
            lane @ 1..=4 => format!("Guardian · Lane {lane}"),
            id @ 5..=8 => format!("Walker · Lane {}", id - 4),
            9 => "Patron · First phase".into(),
            id @ 10..=11 => format!("Shrine {}", id - 9),
            id @ 12..=15 => format!("Base Guardian · Lane {}", id - 11),
            id => format!("Objective #{id}"),
        }
    }
}

impl MatchInfo {
    pub(super) fn timeline(&self, me: &Line) -> Vec<Moment> {
        let duration = self.header.duration_s;
        let mut moments = Vec::new();
        let mut totals = BTreeMap::<u32, (usize, i64)>::new();
        for player in &self.players {
            let samples: BTreeMap<_, _> = player
                .stats
                .iter()
                .flatten()
                .filter_map(|s| Some((s.time_stamp_s?, i64::from(s.net_worth?))))
                .collect();
            for (at, souls) in samples {
                let (count, lead) = totals.entry(at).or_default();
                *count += 1;
                *lead += if player.team == Team::Amber {
                    souls
                } else {
                    -souls
                };
            }
        }
        let mut leader = 0;
        for (at, (count, amber_lead)) in totals {
            if count != self.players.len() || at > duration {
                continue;
            }
            let sign = amber_lead.signum();
            let changed = leader != 0 && sign == -leader;
            if sign != 0 {
                leader = sign;
            }
            moments.push(Moment {
                at,
                event: MatchEvent::Souls {
                    amber_lead,
                    changed,
                },
            });
        }
        for item in &me.items {
            if item.game_time_s <= duration
                && let Some(name) = upgrade_name(item.item_id)
            {
                moments.push(Moment {
                    at: item.game_time_s,
                    event: MatchEvent::Purchase(name.into()),
                });
            }
        }
        for objective in &self.objectives {
            if (1..=duration).contains(&objective.destroyed_time_s) {
                moments.push(Moment {
                    at: objective.destroyed_time_s,
                    event: MatchEvent::Destroyed {
                        owner: objective.team,
                        objective: objective.name(),
                    },
                });
            }
        }
        for boss in &self.mid_boss {
            if (1..=duration).contains(&boss.destroyed_time_s) {
                moments.push(Moment {
                    at: boss.destroyed_time_s,
                    event: MatchEvent::MidBoss {
                        killed_by: boss.team_killed,
                    },
                });
            }
        }
        moments.sort_by_key(|moment| moment.at);
        moments
    }
}

fn upgrade_name(id: u32) -> Option<&'static str> {
    Some(match id {
        7409189 => "Improved Spirit",
        26002154 => "Melee Charge",
        64550694 => "Runed Gauntlets",
        84321454 => "Quicksilver Reload",
        98582110 => "Stalker",
        112198670 => "Spirit Shielding",
        138320648 => "Patron's Healing",
        194116661 => "Conjure Missiles",
        223594321 => "Spirit Armor",
        230297145 => "Eternal Gift",
        334300056 => "Stamina Mastery",
        339443430 => "Frenzy",
        343572757 => "Spirit Burn",
        365620721 => "Glass Cannon",
        380806748 => "Compress Cooldown",
        381961617 => "Active Reload",
        393974127 => "Slowing Bullets",
        395867183 => "Mystic Shot",
        395944548 => "Torment Pulse",
        424779525 => "Omnicharge Signet",
        465043967 => "Spirit Strike",
        493591231 => "Lightning Scroll",
        499683006 => "Bullet Lifesteal",
        558396679 => "Enduring Spirit",
        564937160 => "Aerial Supremacy",
        600033864 => "Majestic Leap",
        619484391 => "Silence Wave",
        630839635 => "Echo Shard",
        668299740 => "Rapid Rounds",
        673001892 => "Armor Piercer",
        677738769 => "Refresher",
        690458959 => "Express Shot",
        709540378 => "Cultist Sacrifice",
        710436191 => "Capacitor",
        754480263 => "Mystic Expansion",
        787198704 => "Rapid Recharge",
        800008313 => "Crushing Fists",
        805079544 => "Weapon Shielding",
        811521119 => "Tesla Bullets",
        857669956 => "Guardian Ward",
        865846625 => "Leech",
        865958998 => "Veil Walker",
        876563814 => "Spirit Lifesteal",
        915014646 => "Transcendent Cooldown",
        951866250 => "Indomitable",
        968099481 => "Extra Spirit",
        989206714 => "Blood Tribute",
        1009965641 => "Monster Rounds",
        1047818222 => "Debuff Reducer",
        1055679805 => "Vampiric Burst",
        1102081447 => "Mystic Slow",
        1113837674 => "Silencer",
        1132564516 => "Prism Blast",
        1144549437 => "Spirit Shredder",
        1150006784 => "Arcane Surge",
        1152158042 => "Vortex Web",
        1193964439 => "Greater Expansion",
        1200177229 => "Hexafoil Ward",
        1219329868 => "Spirit Sap",
        1235347618 => "Battle Vest",
        1248737459 => "Ammo Scavenger",
        1250307611 => "Juggernaut",
        1252627263 => "Lifestrike",
        1254091416 => "Knockdown",
        1282141666 => "Siphon Bullets",
        1292979587 => "Surge of Power",
        1342610602 => "Close Quarters",
        1371725689 => "Phantom Strike",
        1378931225 => "Metal Skin",
        1396247347 => "Lucky Shot",
        1409190604 => "Fury Trance",
        1414025773 => "Counterspell",
        1414319208 => "Berserker",
        1427630806 => "Healing Tempo",
        1437614329 => "Melee Lifesteal",
        1439347412 => "Mystic Regeneration",
        1497973293 => "Glass Cannon v2",
        1548066885 => "Extended Magazine",
        1558545403 => "Unstable Concoction",
        1644605047 => "Reactive Barrier",
        1662311306 => "Divine Barrier",
        1672893796 => "Grit",
        1710079648 => "Healing Rite",
        1736094134 => "Seraphim Wings",
        1763073141 => "Recharging Rush",
        1770441818 => "Weakening Headshot",
        1797283378 => "Infuser",
        1798666702 => "Shadow Weave",
        1804594021 => "Rescue Beam",
        1813726886 => "Slowing Hex",
        1825399334 => "Electric Slippers",
        1925087134 => "Suppressor",
        1932939246 => "Alchemical Fire",
        1955841979 => "Spellbreaker",
        1976391348 => "Cold Front",
        1998374645 => "Mystic Burst",
        2010028405 => "Headshot Booster",
        2037039379 => "Inhibitor",
        2054088113 => "Mystical Piano",
        2059712766 => "Restorative Locket",
        2061878743 => "Disarming Hex",
        2064029594 => "Opening Rounds",
        2068250483 => "Frostbite Charm",
        2081037738 => "Mystic Vulnerability",
        2095565695 => "Point Blank",
        2108215830 => "Heroic Aura",
        2121044373 => "Tankbuster",
        2142980412 => "Focus Lens",
        2152872419 => "Sharpshooter",
        2163598980 => "Spirit Resilience",
        2221211450 => "Spellslinger",
        2226497419 => "Spiritual Overflow",
        2319629810 => "Shadow Strike",
        2329546537 => "Rebirth",
        2331566268 => "Hex-Sealed Knuckles",
        2356412290 => "Titanic Magazine",
        2407033488 => "Intensifying Magazine",
        2407781327 => "Colossus",
        2417568017 => "Scourge",
        2447176615 => "Enduring Speed",
        2462046703 => "Golden Goose Egg",
        2463960640 => "Escalating Resilience",
        2480592370 => "Ricochet",
        2481177645 => "Hunter's Aura",
        2519598785 => "Boundless Spirit",
        2533252781 => "Ethereal Shift",
        2566692615 => "Healing Booster",
        2603935618 => "Healbane",
        2617435668 => "Cursed Relic",
        2678489038 => "Hollow Point",
        2717651715 => "Superior Duration",
        2739107182 => "Burst Fire",
        2800629741 => "Magic Carpet",
        2820116164 => "Diviner's Kevlar",
        2829638276 => "Extra Regen",
        2858617477 => "Toughness",
        2922054143 => "Rusted Barrel",
        2947183272 => "Radiant Regeneration",
        2951612397 => "Duration Extender",
        2956256701 => "Healing Nova",
        2971868509 => "Bullet Resist Shredder",
        3005970438 => "Escalating Exposure",
        3028234315 => "Witchmail",
        3074274290 => "Trophy Collector",
        3077079169 => "High-Velocity Rounds",
        3133167885 => "Silencer",
        3140772621 => "Bullet Resilience",
        3144988365 => "Decay",
        3190916303 => "Spirit Snatch",
        3261353684 => "Superior Cooldown",
        3269957497 => "Infinite Rounds",
        3270001687 => "Warp Stone",
        3294954488 => "Ballistic Enchantment",
        3331811235 => "Long Range",
        3346798998 => "Endless Magazine",
        3357231760 => "Unstoppable",
        3361075077 => "Return Fire",
        3361811174 => "Cheat Death",
        3399065363 => "Sprint Boots",
        3403085434 => "Fleetfoot",
        3456645009 => "Shadow Step",
        3491236900 => "Plated Armor",
        3523480953 => "Cloak of Opportunity",
        3568217437 => "Haunting Shot",
        3577481646 => "Mystic Reverb",
        3585132399 => "Fortitude",
        3633614685 => "Extra Health",
        3647584222 => "Split Shot",
        3696726732 => "Toxic Bullets",
        3713423303 => "Bullet Armor",
        3729138568 => "Celestial Blessing",
        3731635960 => "Dispel Magic",
        3776945997 => "Extra Charge",
        3791587546 => "Weighted Shots",
        3812615317 => "Arctic Blast",
        3830846077 => "Majestic Leap - Disabled",
        3862866912 => "Restorative Shot",
        3884003354 => "Crippling Headshot",
        3893702034 => "Timeless Emblem",
        3913864662 => "Soul Explosion",
        3919289022 => "Mercurial Magnum",
        3927044172 => "Haunting Scream",
        3949773228 => "Nullification Burst",
        3970837787 => "Enchanter's Emblem",
        3977876567 => "Kinetic Dash",
        4003032160 => "Soul Rebirth",
        4050602737 => "Mystic Conduit",
        4053935515 => "Headhunter",
        4075861416 => "Spirit Rend",
        4104549924 => "Swift Striker",
        4121584236 => "Shrink Ray",
        4139877411 => "Extra Stamina",
        4149380528 => "Apex Combat",
        4204808176 => "Rebuttal",
        4238249888 => "Ancient Shield",
        _ => return None,
    })
}
